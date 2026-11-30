#include <jni.h>
#include <string>
#include <vector>
#include <memory>
#include <mutex>
#include <atomic>
#include <thread>
#include <fstream>
#include <sstream>
#include <chrono>
#include <filesystem>
#include <algorithm>
#include <map>
#include <curl/curl.h>
#include <android/log.h>

#define LOG_TAG "IDR_Native"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

namespace idr_android
{
    // Escape untrusted strings before embedding them in JNI JSON responses.
    std::string EscapeJson(const std::string &value)
    {
        std::string escaped;
        escaped.reserve(value.size() + 8);
        for (unsigned char ch : value)
        {
            switch (ch)
            {
            case '"': escaped += "\\\""; break;
            case '\\': escaped += "\\\\"; break;
            case '\b': escaped += "\\b"; break;
            case '\f': escaped += "\\f"; break;
            case '\n': escaped += "\\n"; break;
            case '\r': escaped += "\\r"; break;
            case '\t': escaped += "\\t"; break;
            default:
                if (ch < 0x20)
                {
                    const char hex[] = "0123456789abcdef";
                    escaped += "\\u00";
                    escaped += hex[(ch >> 4) & 0x0f];
                    escaped += hex[ch & 0x0f];
                }
                else
                {
                    escaped += static_cast<char>(ch);
                }
            }
        }
        return escaped;
    }

    namespace net
    {

        // Minimal real libcurl helpers used by NativeDownloadTask. This mirrors the
        // desktop engine's approach (HEAD probe -> parallel byte-range GETs -> reassemble)
        // but stays in one file since Android doesn't share the desktop's network/ layer.

        constexpr const char *kUserAgent = "Mozilla/5.0 (Linux; Android) InternetDownloader/1.0";

        // Settings › Network (proxy, user agent, connect timeout, extra headers) and what the
        // in-app browser sent with a link (page and cookies), keyed by the link.
        struct NetOptions
        {
            std::string proxy;
            std::string userAgent;
            std::string headers; // "Name: value" lines
            long connectTimeout = 15;
        };
        NetOptions g_net;
        std::map<std::string, std::pair<std::string, std::string>> g_urlHeaders;
        // Per-download speed limit, bytes/s for each connection of that link (0 = none).
        std::map<std::string, int64_t> g_urlLimit;
        std::mutex g_netMutex;

        struct HeaderList
        {
            curl_slist *list = nullptr;
            ~HeaderList()
            {
                if (list)
                    curl_slist_free_all(list);
            }
        };

        void ApplyNetOptions(CURL *curl, const std::string &url, HeaderList &extra)
        {
            NetOptions o;
            std::pair<std::string, std::string> req;
            {
                std::lock_guard<std::mutex> lock(g_netMutex);
                o = g_net;
                auto it = g_urlHeaders.find(url);
                if (it != g_urlHeaders.end())
                    req = it->second;
                auto lim = g_urlLimit.find(url);
                if (lim != g_urlLimit.end() && lim->second > 0)
                    curl_easy_setopt(curl, CURLOPT_MAX_RECV_SPEED_LARGE, static_cast<curl_off_t>(lim->second));
            }
            curl_easy_setopt(curl, CURLOPT_CONNECTTIMEOUT, o.connectTimeout > 0 ? o.connectTimeout : 15L);
            // libcurl copies string options, so the locals may go away after this.
            curl_easy_setopt(curl, CURLOPT_USERAGENT, o.userAgent.empty() ? kUserAgent : o.userAgent.c_str());
            if (!o.proxy.empty())
                curl_easy_setopt(curl, CURLOPT_PROXY, o.proxy.c_str());
            if (!req.first.empty())
                curl_easy_setopt(curl, CURLOPT_REFERER, req.first.c_str());
            if (!req.second.empty())
                curl_easy_setopt(curl, CURLOPT_COOKIE, req.second.c_str());
            size_t start = 0;
            while (start < o.headers.size())
            {
                size_t end = o.headers.find('\n', start);
                if (end == std::string::npos)
                    end = o.headers.size();
                std::string line = o.headers.substr(start, end - start);
                while (!line.empty() && (line.back() == '\r' || line.back() == ' '))
                    line.pop_back();
                if (line.find(':') != std::string::npos)
                    extra.list = curl_slist_append(extra.list, line.c_str());
                start = end + 1;
            }
            if (extra.list)
                curl_easy_setopt(curl, CURLOPT_HTTPHEADER, extra.list);
        }

        struct ProbeResult
        {
            bool ok{false};
            int64_t contentLength{-1};
            bool acceptRanges{false};
        };

        size_t DiscardWriteCallback(char *, size_t size, size_t nmemb, void *)
        {
            return size * nmemb; // HEAD probe: ignore body
        }

        size_t HeaderCallback(char *buffer, size_t size, size_t nitems, void *userdata)
        {
            auto *out = static_cast<ProbeResult *>(userdata);
            size_t total = size * nitems;
            std::string line(buffer, total);
            if (line.find("Accept-Ranges") != std::string::npos && line.find("bytes") != std::string::npos)
            {
                out->acceptRanges = true;
            }
            return total;
        }

        ProbeResult Probe(const std::string &url)
        {
            ProbeResult result;
            CURL *curl = curl_easy_init();
            if (!curl)
                return result;

            curl_easy_setopt(curl, CURLOPT_URL, url.c_str());
            curl_easy_setopt(curl, CURLOPT_NOBODY, 1L);
            curl_easy_setopt(curl, CURLOPT_FOLLOWLOCATION, 1L);
            curl_easy_setopt(curl, CURLOPT_LOW_SPEED_LIMIT, 1L);
            curl_easy_setopt(curl, CURLOPT_LOW_SPEED_TIME, 30L);
            curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L);
            HeaderList extraHeaders;
            ApplyNetOptions(curl, url, extraHeaders);
            curl_easy_setopt(curl, CURLOPT_HEADERFUNCTION, HeaderCallback);
            curl_easy_setopt(curl, CURLOPT_HEADERDATA, &result);

            CURLcode res = curl_easy_perform(curl);
            long httpCode = 0;
            curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &httpCode);
            if (res == CURLE_OK && httpCode >= 200 && httpCode < 300)
            {
                curl_off_t cl = -1;
                curl_easy_getinfo(curl, CURLINFO_CONTENT_LENGTH_DOWNLOAD_T, &cl);
                result.contentLength = static_cast<int64_t>(cl);
                result.ok = true;
            }

            curl_easy_cleanup(curl);
            return result;
        }

        struct RangeWriteContext
        {
            std::ofstream *out{nullptr};
            std::atomic<uint64_t> *downloadedCounter{nullptr};
            std::atomic<bool> *stopRequested{nullptr};
            std::string contentRange;
        };

        size_t RangeHeaderCallback(char *buffer, size_t size, size_t nitems, void *userp)
        {
            auto *ctx = static_cast<RangeWriteContext *>(userp);
            const size_t total = size * nitems;
            if (!ctx) return total;
            const std::string line(buffer, total);
            // A redirect can emit multiple header blocks; only use the final block's
            // Content-Range value for validating the final HTTP response.
            if (line.rfind("HTTP/", 0) == 0)
                ctx->contentRange.clear();
            const std::string prefix = "Content-Range:";
            if (line.rfind(prefix, 0) == 0)
            {
                const size_t valueStart = line.find_first_not_of(" \t", prefix.size());
                const size_t valueEnd = line.find_last_not_of("\r\n \t");
                ctx->contentRange = valueStart == std::string::npos || valueEnd < valueStart
                    ? std::string()
                    : line.substr(valueStart, valueEnd - valueStart + 1);
            }
            return total;
        }

        // Shared speed limit for every transfer (bytes per second, 0 = none). Each write
        // takes its bytes from one budget; a transfer that overdraws it sleeps off the debt.
        std::atomic<int64_t> g_speedLimit{0};
        std::mutex g_rateMutex;
        double g_rateTokens = 0;
        std::chrono::steady_clock::time_point g_rateLast = std::chrono::steady_clock::now();

        void Throttle(size_t bytes)
        {
            const int64_t limit = g_speedLimit.load();
            if (limit <= 0) return;
            double waitSeconds = 0;
            {
                std::lock_guard<std::mutex> lock(g_rateMutex);
                const auto now = std::chrono::steady_clock::now();
                const double elapsed = std::chrono::duration<double>(now - g_rateLast).count();
                g_rateLast = now;
                g_rateTokens = std::min(static_cast<double>(limit), g_rateTokens + elapsed * static_cast<double>(limit));
                g_rateTokens -= static_cast<double>(bytes);
                if (g_rateTokens < 0) waitSeconds = -g_rateTokens / static_cast<double>(limit);
            }
            if (waitSeconds > 0)
                std::this_thread::sleep_for(std::chrono::duration<double>(std::min(waitSeconds, 5.0)));
        }

        size_t RangeWriteCallback(char *contents, size_t size, size_t nmemb, void *userp)
        {
            auto *ctx = static_cast<RangeWriteContext *>(userp);
            if (!ctx || !ctx->out)
                return 0;
            if (ctx->stopRequested && ctx->stopRequested->load())
                return 0; // aborts the transfer

            size_t total = size * nmemb;
            Throttle(total);
            if (!ctx->out->write(contents, static_cast<std::streamsize>(total)))
                return 0;
            if (ctx->downloadedCounter)
                *ctx->downloadedCounter += total;
            return total;
        }

        // Downloads [start, end] (inclusive; end < 0 means "to end of file") into partPath.
        // Returns true on success.
        bool DownloadRange(const std::string &url, const std::string &partPath, int64_t start, int64_t end,
                           std::atomic<uint64_t> &downloadedCounter, std::atomic<bool> &stopRequested,
                           bool requireRange = false)
        {
            std::ofstream out(partPath, std::ios::binary | std::ios::app);
            if (!out.is_open())
                return false;

            CURL *curl = curl_easy_init();
            if (!curl)
                return false;

            RangeWriteContext ctx{&out, &downloadedCounter, &stopRequested, {}};

            curl_easy_setopt(curl, CURLOPT_URL, url.c_str());
            if (!(start == 0 && end < 0))
            {
                std::string range = end >= 0 ? (std::to_string(start) + "-" + std::to_string(end))
                                             : (std::to_string(start) + "-");
                curl_easy_setopt(curl, CURLOPT_RANGE, range.c_str());
            }
            curl_easy_setopt(curl, CURLOPT_FOLLOWLOCATION, 1L);
            curl_easy_setopt(curl, CURLOPT_LOW_SPEED_LIMIT, 1L);
            curl_easy_setopt(curl, CURLOPT_LOW_SPEED_TIME, 30L);
            curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L);
            HeaderList extraHeaders;
            ApplyNetOptions(curl, url, extraHeaders);
            curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, RangeWriteCallback);
            curl_easy_setopt(curl, CURLOPT_WRITEDATA, &ctx);
            curl_easy_setopt(curl, CURLOPT_HEADERFUNCTION, RangeHeaderCallback);
            curl_easy_setopt(curl, CURLOPT_HEADERDATA, &ctx);

            CURLcode res = curl_easy_perform(curl);
            long httpCode = 0;
            curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &httpCode);
            curl_easy_cleanup(curl);
            out.flush();
            if (!out.good()) return false;

            if (res != CURLE_OK || httpCode < 200 || httpCode >= 300)
                return false;

            if (requireRange)
            {
                if (httpCode != 206) return false;
                const std::string expectedPrefix = "bytes " + std::to_string(start) + "-";
                if (ctx.contentRange.rfind(expectedPrefix, 0) != 0) return false;
                if (end >= 0)
                {
                    const std::string exactPrefix = "bytes " + std::to_string(start) + "-" +
                        std::to_string(end) + "/";
                    if (ctx.contentRange.rfind(exactPrefix, 0) != 0) return false;
                    std::error_code sizeError;
                    const uint64_t actual = std::filesystem::file_size(partPath, sizeError);
                    if (sizeError || actual != static_cast<uint64_t>(end - start + 1)) return false;
                }
            }
            return true;
        }

    } // namespace net

    enum class Status
    {
        Queued = 0,
        Downloading = 1,
        Paused = 2,
        Completed = 3,
        Error = 4
    };

    struct NativeDownloadTask
    {
        int id{0};
        std::string url;
        std::string destination;
        std::string filename;
        bool isTorrent{false};

        std::atomic<uint64_t> totalBytes{0};
        std::atomic<uint64_t> downloadedBytes{0};
        std::atomic<double> speed{0.0};
        std::atomic<Status> status{Status::Queued};
        std::atomic<int> numThreads{4};
        std::atomic<bool> stopRequested{false};
        /** False when the server doesn't accept ranges: a failure can't continue, only restart. */
        std::atomic<bool> resumable{true};

        std::thread workerThread;

        NativeDownloadTask(int taskId, const std::string &u, const std::string &dest, int threads)
            : id(taskId), url(u), destination(dest), numThreads(threads)
        {
            if (url.find("magnet:?") == 0 || url.rfind(".torrent") != std::string::npos)
            {
                isTorrent = true;
                filename = "torrent_download_" + std::to_string(id);
            }
            else
            {
                size_t pos = url.find_last_of('/');
                if (pos != std::string::npos && pos + 1 < url.length())
                {
                    std::string sub = url.substr(pos + 1);
                    size_t q = sub.find('?');
                    filename = (q != std::string::npos) ? sub.substr(0, q) : sub;
                }
                else
                {
                    filename = "download_" + std::to_string(id) + ".bin";
                }
            }
        }

        ~NativeDownloadTask()
        {
            Stop();
            if (workerThread.joinable())
                workerThread.join();
        }

        void Start()
        {
            if (status == Status::Downloading)
                return;
            status = Status::Downloading;
            stopRequested = false;

            if (workerThread.joinable())
            {
                workerThread.join();
            }

            workerThread = std::thread(&NativeDownloadTask::ExecuteDownload, this);
        }

        void Pause()
        {
            stopRequested = true;
            status = Status::Paused;
            speed = 0.0;
        }

        void Resume()
        {
            if (status == Status::Paused || status == Status::Queued || status == Status::Error)
            {
                Start();
            }
        }

        void Stop()
        {
            stopRequested = true;
            if (status == Status::Downloading)
            {
                status = Status::Paused;
            }
            speed = 0.0;
        }

        void ExecuteDownload()
        {
            LOGI("Starting native download task #%d: %s (Threads: %d)", id, url.c_str(), numThreads.load());

            if (isTorrent)
            {
                // BitTorrent is not yet implemented in the Android build (it would require
                // cross-compiling libtorrent + boost for Android, which the desktop build
                // uses but this native module does not yet link). Report an error instead
                // of faking progress.
                LOGE("Torrent/magnet downloads are not yet supported on Android: %s", url.c_str());
                status = Status::Error;
                return;
            }

            auto probe = net::Probe(url);
            if (probe.ok)
                resumable = probe.acceptRanges;
            if (probe.ok && probe.contentLength > 0)
            {
                totalBytes = static_cast<uint64_t>(probe.contentLength);
            }

            int threads = std::max(1, numThreads.load());
            bool canSegment = probe.ok && probe.acceptRanges && probe.contentLength > 2 * 1024 * 1024 && threads > 1;

            bool success = false;

            if (canSegment)
            {
                uint64_t total = static_cast<uint64_t>(probe.contentLength);
                uint64_t partSize = total / static_cast<uint64_t>(threads);

                std::vector<std::thread> workers;
                std::vector<bool> partOk(threads, false);

                for (int i = 0; i < threads; ++i)
                {
                    int64_t start = static_cast<int64_t>(i * partSize);
                    int64_t end = (i == threads - 1) ? static_cast<int64_t>(total - 1)
                                                     : static_cast<int64_t>((i + 1) * partSize - 1);
                    std::string partPath = destination + ".part" + std::to_string(i);
                    std::error_code removeError;
                    std::filesystem::remove(partPath, removeError);

                    workers.emplace_back([this, i, start, end, partPath, &partOk]()
                                         { partOk[i] = net::DownloadRange(url, partPath, start, end, downloadedBytes, stopRequested, true); });
                }

                for (auto &w : workers)
                {
                    if (w.joinable())
                        w.join();
                }

                bool allOk = std::all_of(partOk.begin(), partOk.end(), [](bool ok)
                                         { return ok; });

                if (allOk && !stopRequested)
                {
                    const std::string assembledPath = destination + ".assembling";
                    std::ofstream finalFile(assembledPath, std::ios::binary | std::ios::trunc);
                    bool assembled = finalFile.is_open();
                    for (int i = 0; assembled && i < threads; ++i)
                    {
                        const std::string partPath = destination + ".part" + std::to_string(i);
                        std::ifstream partFile(partPath, std::ios::binary);
                        if (!partFile.is_open())
                        {
                            assembled = false;
                            break;
                        }
                        finalFile << partFile.rdbuf();
                        assembled = finalFile.good();
                    }
                    finalFile.close();
                    assembled = assembled && finalFile.good();

                    std::error_code sizeError;
                    if (assembled && std::filesystem::file_size(assembledPath, sizeError) == total && !sizeError)
                    {
                        std::error_code renameError;
                        std::filesystem::rename(assembledPath, destination, renameError);
                        assembled = !renameError;
                    }
                    else
                    {
                        assembled = false;
                    }

                    if (assembled)
                    {
                        for (int i = 0; i < threads; ++i)
                        {
                            std::error_code ec;
                            std::filesystem::remove(destination + ".part" + std::to_string(i), ec);
                        }
                    }
                    else
                    {
                        std::error_code cleanupError;
                        std::filesystem::remove(assembledPath, cleanupError);
                    }

                    success = assembled;
                }
            }
            else
            {
                std::error_code sizeError;
                uint64_t existingSize = 0;
                if (std::filesystem::exists(destination, sizeError) && !sizeError)
                {
                    existingSize = std::filesystem::file_size(destination, sizeError);
                    if (sizeError) existingSize = 0;
                }

                if (existingSize > 0)
                {
                    // Download the remainder separately so an ignored Range response
                    // can never append a full response body to the existing partial file.
                    const std::string resumePath = destination + ".resume";
                    std::error_code cleanupError;
                    std::filesystem::remove(resumePath, cleanupError);
                    const bool resumed = net::DownloadRange(url, resumePath,
                        static_cast<int64_t>(existingSize), -1, downloadedBytes, stopRequested, true);
                    if (resumed && !stopRequested)
                    {
                        std::ofstream output(destination, std::ios::binary | std::ios::app);
                        std::ifstream remainder(resumePath, std::ios::binary);
                        if (output.is_open() && remainder.is_open())
                        {
                            output << remainder.rdbuf();
                            success = output.good();
                        }
                        output.close();
                        std::filesystem::remove(resumePath, cleanupError);
                        if (success && totalBytes > 0)
                        {
                            std::error_code finalSizeError;
                            success = std::filesystem::file_size(destination, finalSizeError) == totalBytes &&
                                !finalSizeError;
                        }
                    }
                    else
                    {
                        std::filesystem::remove(resumePath, cleanupError);
                    }
                }
                else
                {
                    std::filesystem::remove(destination, sizeError);
                    success = net::DownloadRange(url, destination, 0, -1, downloadedBytes, stopRequested);
                    if (success && totalBytes > 0)
                    {
                        std::error_code finalSizeError;
                        success = std::filesystem::file_size(destination, finalSizeError) == totalBytes &&
                            !finalSizeError;
                    }
                }
            }

            if (stopRequested)
            {
                return; // paused/cancelled mid-flight; state already reflects that
            }

            speed = 0.0;
            if (success)
            {
                std::error_code ec;
                if (totalBytes == 0 && std::filesystem::exists(destination, ec))
                {
                    totalBytes = static_cast<uint64_t>(std::filesystem::file_size(destination, ec));
                }
                status = Status::Completed;
                LOGI("Native download task #%d completed successfully", id);
            }
            else
            {
                status = Status::Error;
                LOGE("Native download task #%d failed", id);
            }
        }
    };

    class NativeDownloadEngine
    {
    public:
        static NativeDownloadEngine &GetInstance()
        {
            static NativeDownloadEngine instance;
            return instance;
        }

        int AddDownload(const std::string &url, const std::string &dest, int threads = 4)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            int newId = ++m_nextId;
            auto task = std::make_shared<NativeDownloadTask>(newId, url, dest, threads);
            m_tasks.push_back(task);
            task->Start();
            return newId;
        }

        void PauseDownload(int id)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            for (auto &t : m_tasks)
            {
                if (t->id == id)
                {
                    t->Pause();
                    break;
                }
            }
        }

        void ResumeDownload(int id)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            for (auto &t : m_tasks)
            {
                if (t->id == id)
                {
                    t->Resume();
                    break;
                }
            }
        }

        void CancelDownload(int id)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto it = std::find_if(m_tasks.begin(), m_tasks.end(), [id](const std::shared_ptr<NativeDownloadTask> &t)
                                   { return t->id == id; });
            if (it != m_tasks.end())
            {
                (*it)->Stop();
                m_tasks.erase(it);
            }
        }

        std::string GetDownloadJson(int id)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            for (auto &t : m_tasks)
            {
                if (t->id == id)
                {
                    std::stringstream ss;
                    ss << "{"
                       << "\"id\":" << t->id << ","
                       << "\"filename\":\"" << EscapeJson(t->filename) << "\","
                       << "\"downloaded\":" << t->downloadedBytes.load() << ","
                       << "\"total\":" << t->totalBytes.load() << ","
                       << "\"speed\":" << t->speed.load() << ","
                       << "\"status\":" << static_cast<int>(t->status.load()) << ","
                       << "\"threads\":" << t->numThreads.load() << ","
                       << "\"isTorrent\":" << (t->isTorrent ? "true" : "false") << ","
                       << "\"resumable\":" << (t->resumable.load() ? "true" : "false")
                       << "}";
                    return ss.str();
                }
            }
            return "{}";
        }

        std::string GetAllDownloadsJson()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            std::stringstream ss;
            ss << "[";
            for (size_t i = 0; i < m_tasks.size(); ++i)
            {
                auto &t = m_tasks[i];
                if (i > 0)
                    ss << ",";
                ss << "{"
                   << "\"id\":" << t->id << ","
                   << "\"filename\":\"" << EscapeJson(t->filename) << "\","
                   << "\"url\":\"" << EscapeJson(t->url) << "\","
                   << "\"destination\":\"" << EscapeJson(t->destination) << "\","
                   << "\"downloaded\":" << t->downloadedBytes.load() << ","
                   << "\"total\":" << t->totalBytes.load() << ","
                   << "\"speed\":" << t->speed.load() << ","
                   << "\"status\":" << static_cast<int>(t->status.load()) << ","
                   << "\"threads\":" << t->numThreads.load() << ","
                   << "\"isTorrent\":" << (t->isTorrent ? "true" : "false")
                   << "}";
            }
            ss << "]";
            return ss.str();
        }

        void PauseAll()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            for (auto &t : m_tasks)
                t->Pause();
        }

        void ResumeAll()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            for (auto &t : m_tasks)
                t->Resume();
        }

        void RestartDownload(int id)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            for (auto &t : m_tasks)
            {
                if (t->id == id)
                {
                    t->Stop();
                    if (t->workerThread.joinable())
                        t->workerThread.join();
                    std::error_code ec;
                    std::filesystem::remove(t->destination, ec);
                    t->downloadedBytes = 0;
                    t->Start();
                    break;
                }
            }
        }

        void RemoveDownload(int id, bool deleteFile)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto it = std::find_if(m_tasks.begin(), m_tasks.end(), [id](const std::shared_ptr<NativeDownloadTask> &t)
                                   { return t->id == id; });
            if (it != m_tasks.end())
            {
                (*it)->Stop();
                if (deleteFile)
                {
                    std::error_code ec;
                    std::filesystem::remove((*it)->destination, ec);
                }
                m_tasks.erase(it);
            }
        }

    private:
        NativeDownloadEngine() { curl_global_init(CURL_GLOBAL_ALL); }
        int m_nextId{0};
        std::vector<std::shared_ptr<NativeDownloadTask>> m_tasks;
        std::mutex m_mutex;
    };

} // namespace idr_android

// ============================================================================
// JNI Export Functions
// ============================================================================
extern "C"
{

    JNIEXPORT jstring JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_stringFromJNI(
        JNIEnv *env,
        jobject /* this */)
    {
        std::string info = "1nternet Downloader Native C++ Core v1.0.0 (Multi-threaded, libcurl-backed)";
        return env->NewStringUTF(info.c_str());
    }

    JNIEXPORT jint JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeStartDownload(
        JNIEnv *env,
        jobject /* this */,
        jstring urlStr,
        jstring destStr,
        jint threads)
    {
        const char *url = env->GetStringUTFChars(urlStr, nullptr);
        const char *dest = env->GetStringUTFChars(destStr, nullptr);

        int id = idr_android::NativeDownloadEngine::GetInstance().AddDownload(url, dest, threads);

        env->ReleaseStringUTFChars(urlStr, url);
        env->ReleaseStringUTFChars(destStr, dest);
        return id;
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativePauseDownload(
        JNIEnv * /* env */,
        jobject /* this */,
        jint id)
    {
        idr_android::NativeDownloadEngine::GetInstance().PauseDownload(id);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeResumeDownload(
        JNIEnv * /* env */,
        jobject /* this */,
        jint id)
    {
        idr_android::NativeDownloadEngine::GetInstance().ResumeDownload(id);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeCancelDownload(
        JNIEnv * /* env */,
        jobject /* this */,
        jint id)
    {
        idr_android::NativeDownloadEngine::GetInstance().CancelDownload(id);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativePauseAll(
        JNIEnv * /* env */,
        jobject /* this */)
    {
        idr_android::NativeDownloadEngine::GetInstance().PauseAll();
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeResumeAll(
        JNIEnv * /* env */,
        jobject /* this */)
    {
        idr_android::NativeDownloadEngine::GetInstance().ResumeAll();
    }

    JNIEXPORT jstring JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeGetDownloadProgress(
        JNIEnv *env,
        jobject /* this */,
        jint id)
    {
        std::string json = idr_android::NativeDownloadEngine::GetInstance().GetDownloadJson(id);
        return env->NewStringUTF(json.c_str());
    }

    JNIEXPORT jstring JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeGetAllDownloads(
        JNIEnv *env,
        jobject /* this */)
    {
        std::string json = idr_android::NativeDownloadEngine::GetInstance().GetAllDownloadsJson();
        return env->NewStringUTF(json.c_str());
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeRestartDownload(
        JNIEnv * /* env */,
        jobject /* this */,
        jint id)
    {
        idr_android::NativeDownloadEngine::GetInstance().RestartDownload(id);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_MainActivity_nativeRemoveDownload(
        JNIEnv * /* env */,
        jobject /* this */,
        jint id,
        jboolean deleteFile)
    {
        idr_android::NativeDownloadEngine::GetInstance().RemoveDownload(id, deleteFile == JNI_TRUE);
    }

    // Static entry points for NativeEngine (used by the download service).
    JNIEXPORT jstring JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_getAllDownloads(JNIEnv *env, jclass /* cls */)
    {
        std::string json = idr_android::NativeDownloadEngine::GetInstance().GetAllDownloadsJson();
        return env->NewStringUTF(json.c_str());
    }

    JNIEXPORT jint JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_startDownload(JNIEnv *env, jclass /* cls */, jstring urlStr, jstring destStr, jint threads)
    {
        const char *url = env->GetStringUTFChars(urlStr, nullptr);
        const char *dest = env->GetStringUTFChars(destStr, nullptr);
        int id = idr_android::NativeDownloadEngine::GetInstance().AddDownload(url, dest, threads);
        env->ReleaseStringUTFChars(urlStr, url);
        env->ReleaseStringUTFChars(destStr, dest);
        return id;
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_pause(JNIEnv * /* env */, jclass /* cls */, jint id)
    {
        idr_android::NativeDownloadEngine::GetInstance().PauseDownload(id);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_resume(JNIEnv * /* env */, jclass /* cls */, jint id)
    {
        idr_android::NativeDownloadEngine::GetInstance().ResumeDownload(id);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_pauseAll(JNIEnv * /* env */, jclass /* cls */)
    {
        idr_android::NativeDownloadEngine::GetInstance().PauseAll();
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_resumeAll(JNIEnv * /* env */, jclass /* cls */)
    {
        idr_android::NativeDownloadEngine::GetInstance().ResumeAll();
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_setSpeedLimit(JNIEnv * /* env */, jclass /* cls */, jlong bytesPerSecond)
    {
        idr_android::net::g_speedLimit.store(bytesPerSecond > 0 ? static_cast<int64_t>(bytesPerSecond) : 0);
    }

    static std::string JavaString(JNIEnv *env, jstring s)
    {
        if (!s)
            return {};
        const char *chars = env->GetStringUTFChars(s, nullptr);
        std::string out = chars ? chars : "";
        if (chars)
            env->ReleaseStringUTFChars(s, chars);
        return out;
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_setNetworkOptions(JNIEnv *env, jclass /* cls */, jstring proxy, jstring userAgent, jint connectTimeout, jstring headers)
    {
        std::lock_guard<std::mutex> lock(idr_android::net::g_netMutex);
        idr_android::net::g_net.proxy = JavaString(env, proxy);
        idr_android::net::g_net.userAgent = JavaString(env, userAgent);
        idr_android::net::g_net.headers = JavaString(env, headers);
        idr_android::net::g_net.connectTimeout = connectTimeout > 0 ? connectTimeout : 15;
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_restart(JNIEnv * /* env */, jclass /* cls */, jint id)
    {
        idr_android::NativeDownloadEngine::GetInstance().RestartDownload(id);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_setUrlSpeedLimit(JNIEnv *env, jclass /* cls */, jstring url, jlong bytesPerConnection)
    {
        std::lock_guard<std::mutex> lock(idr_android::net::g_netMutex);
        std::string key = JavaString(env, url);
        if (bytesPerConnection > 0)
            idr_android::net::g_urlLimit[key] = static_cast<int64_t>(bytesPerConnection);
        else
            idr_android::net::g_urlLimit.erase(key);
    }

    JNIEXPORT void JNICALL
    Java_com_nishanth_1kj_internetdownloader_NativeEngine_setRequestHeaders(JNIEnv *env, jclass /* cls */, jstring url, jstring referer, jstring cookies)
    {
        std::lock_guard<std::mutex> lock(idr_android::net::g_netMutex);
        idr_android::net::g_urlHeaders[JavaString(env, url)] = {JavaString(env, referer), JavaString(env, cookies)};
    }

} // extern "C"
