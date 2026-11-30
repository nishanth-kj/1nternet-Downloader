#include "manager.h"

#include <libtorrent/add_torrent_params.hpp>
#include <libtorrent/load_torrent.hpp>
#include <libtorrent/magnet_uri.hpp>
#include <libtorrent/session.hpp>
#include <libtorrent/session_params.hpp>
#include <libtorrent/settings_pack.hpp>
#include <libtorrent/torrent_flags.hpp>
#include <libtorrent/torrent_handle.hpp>
#include <libtorrent/torrent_info.hpp>
#include <libtorrent/torrent_status.hpp>
#include <libtorrent/alert_types.hpp>
#include <libtorrent/announce_entry.hpp>
#include <libtorrent/peer_info.hpp>
#include <libtorrent/read_resume_data.hpp>
#include <libtorrent/write_resume_data.hpp>
#include <libtorrent/create_torrent.hpp>
#include <libtorrent/bencode.hpp>
#include <libtorrent/entry.hpp>
#include <libtorrent/ip_filter.hpp>
#include <libtorrent/address.hpp>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <fstream>
#include <iterator>
#include <sstream>
#include <filesystem>
#include <mutex>
#include <system_error>

namespace lt = libtorrent;

namespace idr {
namespace torrent {

namespace {

std::mutex g_settingsMutex;
TorrentSessionSettings g_settings;

std::vector<lt::address> g_banned; // guarded by g_settingsMutex

TorrentSessionSettings CurrentSettings() {
    std::lock_guard<std::mutex> lock(g_settingsMutex);
    return g_settings;
}

lt::settings_pack BuildSettingsPack(const TorrentSessionSettings& s) {
    lt::settings_pack pack;
    const int port = s.randomPort ? 0 : (std::max)(1, (std::min)(65535, s.listenPort));
    const std::string p = std::to_string(port);
    pack.set_str(lt::settings_pack::listen_interfaces, "0.0.0.0:" + p + ",[::]:" + p);
    pack.set_bool(lt::settings_pack::enable_dht, s.dht);
    pack.set_bool(lt::settings_pack::enable_lsd, s.lsd);
    pack.set_bool(lt::settings_pack::enable_upnp, s.upnp);
    pack.set_bool(lt::settings_pack::enable_natpmp, s.natpmp);
    pack.set_bool(lt::settings_pack::anonymous_mode, s.anonymousMode);
    pack.set_bool(lt::settings_pack::enable_incoming_utp, s.utp);
    pack.set_bool(lt::settings_pack::enable_outgoing_utp, s.utp);
    const int policy = s.encryption == 0 ? lt::settings_pack::pe_forced
                     : s.encryption == 2 ? lt::settings_pack::pe_disabled
                                         : lt::settings_pack::pe_enabled;
    pack.set_int(lt::settings_pack::out_enc_policy, policy);
    pack.set_int(lt::settings_pack::in_enc_policy, policy);
    pack.set_int(lt::settings_pack::allowed_enc_level, lt::settings_pack::pe_both);
    pack.set_int(lt::settings_pack::connections_limit, (std::max)(10, s.maxConnections));
    pack.set_int(lt::settings_pack::download_rate_limit, (std::max)(0, s.downloadLimitKBps) * 1024);
    pack.set_int(lt::settings_pack::upload_rate_limit, (std::max)(0, s.uploadLimitKBps) * 1024);
    pack.set_bool(lt::settings_pack::announce_to_all_trackers, s.announceToAllTrackers);
    pack.set_bool(lt::settings_pack::announce_to_all_tiers, s.announceToAllTrackers);
    pack.set_bool(lt::settings_pack::validate_https_trackers, s.validateHttpsTrackers);
    if (!s.userAgent.empty()) pack.set_str(lt::settings_pack::user_agent, s.userAgent);
    // Queue limits only affect auto-managed torrents, which we use only when a queue is set.
    pack.set_int(lt::settings_pack::active_downloads, s.activeDownloads > 0 ? s.activeDownloads : -1);
    pack.set_int(lt::settings_pack::active_seeds, s.activeSeeds > 0 ? s.activeSeeds : -1);
    pack.set_int(lt::settings_pack::active_limit, s.activeLimit > 0 ? s.activeLimit : -1);
    // Proxy
    const bool auth = !s.proxyUser.empty();
    int type = lt::settings_pack::none;
    if (s.proxyType == 1) type = auth ? lt::settings_pack::socks5_pw : lt::settings_pack::socks5;
    if (s.proxyType == 2) type = auth ? lt::settings_pack::http_pw : lt::settings_pack::http;
    pack.set_int(lt::settings_pack::proxy_type, type);
    if (type != lt::settings_pack::none) {
        pack.set_str(lt::settings_pack::proxy_hostname, s.proxyHost);
        pack.set_int(lt::settings_pack::proxy_port, s.proxyPort);
        pack.set_str(lt::settings_pack::proxy_username, s.proxyUser);
        pack.set_str(lt::settings_pack::proxy_password, s.proxyPassword);
        pack.set_bool(lt::settings_pack::proxy_hostnames, true);
        pack.set_bool(lt::settings_pack::proxy_peer_connections, s.proxyPeers);
        pack.set_bool(lt::settings_pack::proxy_tracker_connections, true);
    }
    return pack;
}

lt::session_params BuildSessionParams() {
    return lt::session_params(BuildSettingsPack(CurrentSettings()));
}

// Set once the session exists, so ApplySettings knows whether to push changes now.
std::atomic<TorrentManager*> g_liveManager{nullptr};

template <typename Hash>
std::string HexOf(const Hash& hash) {
    std::ostringstream os;
    os << hash;
    return os.str();
}

// Reads an IP filter: eMule .dat ("1.2.3.0 - 1.2.3.255 , 100 , name"; level <= 127 blocks)
// or .p2p ("name:1.2.3.0-1.2.3.255"). Lines that don't parse are skipped.
lt::ip_filter LoadIpFilter(const std::string& file, int& rules) {
    lt::ip_filter f;
    rules = 0;
    std::ifstream in(file);
    std::string line;
    auto trim = [](std::string v) {
        const auto b = v.find_first_not_of(" \t\r");
        const auto e = v.find_last_not_of(" \t\r");
        return b == std::string::npos ? std::string() : v.substr(b, e - b + 1);
    };
    // "001.002.003.004" -> "1.2.3.4" (leading zeros would be read as octal)
    auto clean = [&](const std::string& ip) {
        std::string out, part;
        std::istringstream ss(trim(ip));
        while (std::getline(ss, part, '.')) {
            part = trim(part);
            const auto nz = part.find_first_not_of('0');
            out += (out.empty() ? "" : ".") + (nz == std::string::npos ? std::string("0") : part.substr(nz));
        }
        return out;
    };
    while (std::getline(in, line)) {
        if (line.empty() || line[0] == '#' || line.rfind("//", 0) == 0) continue;
        std::string range = line;
        if (const auto colon = line.rfind(':'); colon != std::string::npos && line.find(',') == std::string::npos) {
            range = line.substr(colon + 1); // .p2p
        } else if (const auto comma = line.find(','); comma != std::string::npos) {
            const auto comma2 = line.find(',', comma + 1);
            const int level = std::atoi(trim(line.substr(comma + 1, comma2 - comma - 1)).c_str());
            if (level > 127) continue; // .dat: above 127 means allowed
            range = line.substr(0, comma);
        }
        const auto dash = range.find('-');
        if (dash == std::string::npos) continue;
        lt::error_code e1, e2;
        const auto first = lt::make_address(clean(range.substr(0, dash)), e1);
        const auto last = lt::make_address(clean(range.substr(dash + 1)), e2);
        if (e1 || e2 || first.is_v4() != last.is_v4()) continue;
        f.add_rule(first, last, lt::ip_filter::blocked);
        ++rules;
    }
    return f;
}

std::filesystem::path ResumeFile(const std::string& dir, const lt::info_hash_t& ih) {
    return std::filesystem::path(dir) / (HexOf(ih.get_best()) + ".fastresume");
}

} // namespace

// ---------------------------------------------------------------------------
// TorrentTask
// ---------------------------------------------------------------------------

struct TorrentTask::Impl {
    bool firstLast{false};
    lt::torrent_handle handle;
};

TorrentTask::TorrentTask(int id, std::string source, std::string destinationDir)
    : m_impl(std::make_unique<Impl>())
    , m_id(id)
    , m_source(std::move(source))
    , m_destinationDir(std::move(destinationDir))
{
}

TorrentTask::~TorrentTask() = default;

TorrentSnapshot TorrentTask::GetSnapshot() const {
    TorrentSnapshot snap;

    if (!m_impl || !m_impl->handle.is_valid()) {
        snap.status = TorrentStatus::Error;
        return snap;
    }

    lt::torrent_status st = m_impl->handle.status();

    snap.name = st.name;
    snap.totalBytes = st.total_wanted > 0 ? static_cast<uint64_t>(st.total_wanted) : 0;
    snap.downloadedBytes = st.total_wanted_done > 0 ? static_cast<uint64_t>(st.total_wanted_done) : 0;
    snap.uploadedBytes = st.total_payload_upload > 0 ? static_cast<uint64_t>(st.total_payload_upload) : 0;
    snap.downloadSpeed = static_cast<double>(st.download_payload_rate);
    snap.uploadSpeed = static_cast<double>(st.upload_payload_rate);
    snap.peers = st.num_peers;
    snap.seeds = st.num_seeds;

    const bool paused = static_cast<bool>(st.flags & lt::torrent_flags::paused);

    if (st.errc) {
        snap.status = TorrentStatus::Error;
    } else if (paused) {
        snap.status = TorrentStatus::Paused;
    } else if (st.state == lt::torrent_status::seeding) {
        snap.status = TorrentStatus::Seeding;
    } else if (st.is_finished || st.state == lt::torrent_status::finished) {
        snap.status = TorrentStatus::Completed;
    } else {
        snap.status = TorrentStatus::Downloading;
    }

    return snap;
}

void TorrentTask::Pause() {
    if (m_impl && m_impl->handle.is_valid()) {
        // An auto-managed torrent can be resumed by the session's queueing logic,
        // which would undo a pause the user asked for.
        m_impl->handle.unset_flags(lt::torrent_flags::auto_managed);
        m_impl->handle.pause();
    }
}

void TorrentTask::Resume() {
    if (m_impl && m_impl->handle.is_valid()) {
        // With a queue, the session decides when it actually runs.
        if (CurrentSettings().activeLimit > 0 || CurrentSettings().activeDownloads > 0) {
            m_impl->handle.set_flags(lt::torrent_flags::auto_managed);
        } else {
            m_impl->handle.unset_flags(lt::torrent_flags::auto_managed);
        }
        m_impl->handle.resume();
    }
}

std::string TorrentTask::GetError() const {
    if (!m_impl || !m_impl->handle.is_valid()) return "torrent handle is no longer valid";
    lt::torrent_status st = m_impl->handle.status();
    return st.errc ? st.errc.message() : std::string();
}

std::vector<TorrentFileInfo> TorrentTask::GetFiles() const {
    std::vector<TorrentFileInfo> out;
    if (!m_impl || !m_impl->handle.is_valid()) return out;
    auto ti = m_impl->handle.torrent_file();
    if (!ti) return out; // magnet without metadata yet
    const lt::file_storage& fs = ti->layout();
    std::vector<std::int64_t> progress = m_impl->handle.file_progress(lt::torrent_handle::piece_granularity);
    std::vector<lt::download_priority_t> prios = m_impl->handle.get_file_priorities();
    for (lt::file_index_t i : fs.file_range()) {
        if (fs.pad_file_at(i)) continue;
        const int idx = static_cast<int>(i);
        TorrentFileInfo f;
        f.index = idx;
        f.path = fs.file_path(i);
        f.size = static_cast<uint64_t>(fs.file_size(i));
        f.done = idx < static_cast<int>(progress.size()) ? static_cast<uint64_t>(progress[idx]) : 0;
        f.priority = idx < static_cast<int>(prios.size()) ? static_cast<int>(static_cast<std::uint8_t>(prios[idx])) : 4;
        out.push_back(std::move(f));
    }
    return out;
}

void TorrentTask::SetFilePriority(int index, int priority) {
    if (!m_impl || !m_impl->handle.is_valid() || index < 0) return;
    const int p = (std::max)(0, (std::min)(7, priority));
    m_impl->handle.file_priority(lt::file_index_t{index}, lt::download_priority_t{static_cast<std::uint8_t>(p)});
}

std::vector<TorrentTrackerInfo> TorrentTask::GetTrackers() const {
    std::vector<TorrentTrackerInfo> out;
    if (!m_impl || !m_impl->handle.is_valid()) return out;
    for (const lt::announce_entry& ae : m_impl->handle.trackers()) {
        TorrentTrackerInfo t;
        t.url = ae.url;
        t.tier = ae.tier;
        bool updating = false, working = false, failed = false;
        for (const auto& ep : ae.endpoints) {
            for (const auto& ih : ep.info_hashes) {
                if (ih.updating) updating = true;
                if (ih.fails > 0) failed = true;
                if (ih.fails == 0 && ih.start_sent) working = true;
                if (ih.scrape_complete >= 0) t.seeds = (std::max)(t.seeds, ih.scrape_complete);
                if (ih.scrape_incomplete >= 0) t.peers = (std::max)(t.peers, ih.scrape_incomplete);
                if (ih.scrape_downloaded >= 0) t.downloaded = (std::max)(t.downloaded, ih.scrape_downloaded);
                if (t.message.empty()) {
                    if (!ih.message.empty()) t.message = ih.message;
                    else if (ih.last_error) t.message = ih.last_error.message();
                }
            }
        }
        t.status = updating ? 2 : working ? 1 : failed ? 3 : 0;
        out.push_back(std::move(t));
    }
    return out;
}

std::vector<TorrentPeerInfo> TorrentTask::GetPeers() const {
    std::vector<TorrentPeerInfo> out;
    if (!m_impl || !m_impl->handle.is_valid()) return out;
    std::vector<lt::peer_info> peers;
    m_impl->handle.get_peer_info(peers);
    out.reserve(peers.size());
    for (const lt::peer_info& p : peers) {
        TorrentPeerInfo o;
        std::ostringstream addr;
        const auto ep = p.remote_endpoint();
        addr << ep.address().to_string() << ":" << ep.port();
        o.address = addr.str();
        o.client = p.client;
        o.downSpeed = static_cast<double>(p.payload_down_speed);
        o.upSpeed = static_cast<double>(p.payload_up_speed);
        o.progress = p.progress;
        o.downloaded = static_cast<uint64_t>((std::max)(std::int64_t{0}, p.total_download));
        o.uploaded = static_cast<uint64_t>((std::max)(std::int64_t{0}, p.total_upload));
        o.seed = static_cast<bool>(p.flags & lt::peer_info::seed);
        out.push_back(std::move(o));
    }
    return out;
}

TorrentExtraInfo TorrentTask::GetExtra() const {
    TorrentExtraInfo x;
    if (!m_impl || !m_impl->handle.is_valid()) return x;
    lt::torrent_status st = m_impl->handle.status();
    x.allTimeUpload = static_cast<uint64_t>((std::max)(std::int64_t{0}, st.all_time_upload));
    x.allTimeDownload = static_cast<uint64_t>((std::max)(std::int64_t{0}, st.all_time_download));
    x.seedingSeconds = static_cast<int64_t>(st.seeding_duration.count());
    x.activeSeconds = static_cast<int64_t>(st.active_duration.count());
    x.piecesHave = st.num_pieces;
    x.savePath = st.save_path;
    x.infoHash = HexOf(m_impl->handle.info_hashes().get_best());
    if (auto ti = m_impl->handle.torrent_file()) {
        x.numPieces = ti->num_pieces();
        x.pieceLength = ti->piece_length();
    }
    return x;
}

void TorrentTask::SetSequential(bool on) {
    if (!m_impl || !m_impl->handle.is_valid()) return;
    if (on) m_impl->handle.set_flags(lt::torrent_flags::sequential_download);
    else m_impl->handle.unset_flags(lt::torrent_flags::sequential_download);
}

bool TorrentTask::IsSequential() const {
    if (!m_impl || !m_impl->handle.is_valid()) return false;
    return static_cast<bool>(m_impl->handle.flags() & lt::torrent_flags::sequential_download);
}

void TorrentTask::AddTracker(const std::string& url) {
    if (!m_impl || !m_impl->handle.is_valid() || url.empty()) return;
    m_impl->handle.add_tracker(lt::announce_entry(url));
}

void TorrentTask::ForceRecheck() {
    if (m_impl && m_impl->handle.is_valid()) m_impl->handle.force_recheck();
}

void TorrentTask::ForceReannounce() {
    if (m_impl && m_impl->handle.is_valid()) m_impl->handle.force_reannounce();
}

void TorrentTask::SetLimits(int downloadKBps, int uploadKBps) {
    if (!m_impl || !m_impl->handle.is_valid()) return;
    m_impl->handle.set_download_limit(downloadKBps > 0 ? downloadKBps * 1024 : -1);
    m_impl->handle.set_upload_limit(uploadKBps > 0 ? uploadKBps * 1024 : -1);
}

void TorrentTask::GetLimits(int& downloadKBps, int& uploadKBps) const {
    downloadKBps = uploadKBps = 0;
    if (!m_impl || !m_impl->handle.is_valid()) return;
    const int d = m_impl->handle.download_limit();
    const int u = m_impl->handle.upload_limit();
    downloadKBps = d > 0 ? d / 1024 : 0;
    uploadKBps = u > 0 ? u / 1024 : 0;
}

void TorrentTask::ForceStart() {
    if (!m_impl || !m_impl->handle.is_valid()) return;
    m_impl->handle.unset_flags(lt::torrent_flags::auto_managed);
    m_impl->handle.resume();
}

void TorrentTask::SetSuperSeeding(bool on) {
    if (!m_impl || !m_impl->handle.is_valid()) return;
    if (on) m_impl->handle.set_flags(lt::torrent_flags::super_seeding);
    else m_impl->handle.unset_flags(lt::torrent_flags::super_seeding);
}

void TorrentTask::SetFirstLastPiecesFirst(bool on) {
    if (!m_impl || !m_impl->handle.is_valid()) return;
    m_impl->firstLast = on;
    auto ti = m_impl->handle.torrent_file();
    if (!ti) return; // magnet without metadata yet
    const lt::file_storage& fs = ti->layout();
    const auto prio = on ? lt::top_priority : lt::default_priority;
    for (lt::file_index_t f : fs.file_range()) {
        const std::int64_t size = fs.file_size(f);
        if (size <= 0) continue;
        const lt::piece_index_t first = fs.map_file(f, 0, 0).piece;
        const lt::piece_index_t last = fs.map_file(f, size - 1, 0).piece;
        m_impl->handle.piece_priority(first, prio);
        m_impl->handle.piece_priority(last, prio);
    }
}

int TorrentTask::GetFlags() const {
    if (!m_impl || !m_impl->handle.is_valid()) return 0;
    const auto fl = m_impl->handle.flags();
    int out = 0;
    if (fl & lt::torrent_flags::super_seeding) out |= 1;
    if (m_impl->firstLast) out |= 2;
    if (fl & lt::torrent_flags::auto_managed) out |= 4;
    return out;
}

std::vector<std::string> TorrentTask::WebSeeds() const {
    std::vector<std::string> out;
    if (!m_impl || !m_impl->handle.is_valid()) return out;
    for (const auto& s : m_impl->handle.url_seeds()) out.push_back(s);
    return out;
}

bool TorrentTask::ConnectPeer(const std::string& ip, int port) {
    if (!m_impl || !m_impl->handle.is_valid() || port <= 0 || port > 65535) return false;
    lt::error_code ec;
    const auto addr = lt::make_address(ip, ec);
    if (ec) return false;
    m_impl->handle.connect_peer(lt::tcp::endpoint(addr, static_cast<std::uint16_t>(port)));
    return true;
}

void TorrentTask::MoveStorage(const std::string& newDir) {
    if (!m_impl || !m_impl->handle.is_valid() || newDir.empty()) return;
    std::error_code ec;
    std::filesystem::create_directories(newDir, ec);
    m_impl->handle.move_storage(newDir, lt::move_flags_t::dont_replace);
    m_destinationDir = newDir;
}

std::vector<uint8_t> TorrentTask::GetPieces() const {
    std::vector<uint8_t> out;
    if (!m_impl || !m_impl->handle.is_valid()) return out;
    lt::torrent_status st = m_impl->handle.status(lt::torrent_handle::query_pieces);
    out.resize(static_cast<size_t>(st.pieces.size()));
    for (int i = 0; i < st.pieces.size(); ++i) {
        out[static_cast<size_t>(i)] = st.pieces.get_bit(lt::piece_index_t{i}) ? 1 : 0;
    }
    return out;
}

void TorrentTask::Stop() {
    Pause();
}

// ---------------------------------------------------------------------------
// TorrentManager
// ---------------------------------------------------------------------------

struct TorrentManager::Impl {
    lt::session session;
    std::vector<std::shared_ptr<TorrentTask>> tasks;
    std::mutex mutex;
    std::mutex resumeMutex; // only one caller may pop alerts at a time
    std::string resumeDir;
    int nextId{1};

    Impl() : session(BuildSessionParams()) { ApplyIpFilter(session, CurrentSettings()); }

    static void ApplyIpFilter(lt::session& s, const TorrentSessionSettings& settings) {
        int rules = 0;
        lt::ip_filter f = settings.ipFilterFile.empty() ? lt::ip_filter() : LoadIpFilter(settings.ipFilterFile, rules);
        {
            std::lock_guard<std::mutex> lock(g_settingsMutex);
            for (const auto& a : g_banned) f.add_rule(a, a, lt::ip_filter::blocked);
        }
        s.set_ip_filter(f);
    }
};

TorrentManager::TorrentManager() : m_impl(std::make_unique<Impl>()) {
    g_liveManager.store(this);
}
TorrentManager::~TorrentManager() {
    g_liveManager.store(nullptr);
}

void TorrentManager::ApplySettings(const TorrentSessionSettings& settings) {
    {
        std::lock_guard<std::mutex> lock(g_settingsMutex);
        g_settings = settings;
    }
    if (TorrentManager* live = g_liveManager.load()) {
        live->m_impl->session.apply_settings(BuildSettingsPack(settings));
        Impl::ApplyIpFilter(live->m_impl->session, settings);
    }
}

int TorrentManager::SetBanned(const std::vector<std::string>& addresses) {
    std::vector<lt::address> parsed;
    for (const auto& text : addresses) {
        lt::error_code ec;
        const auto a = lt::make_address(text, ec);
        if (!ec) parsed.push_back(a);
    }
    const int count = static_cast<int>(parsed.size());
    {
        std::lock_guard<std::mutex> lock(g_settingsMutex);
        g_banned = std::move(parsed);
    }
    if (TorrentManager* live = g_liveManager.load()) {
        Impl::ApplyIpFilter(live->m_impl->session, CurrentSettings());
    }
    return count;
}

TorrentManager& TorrentManager::GetInstance() {
    static TorrentManager instance;
    return instance;
}

std::shared_ptr<TorrentTask> TorrentManager::AddTorrent(const std::string& source, const std::string& destinationDir, bool autoStart) {
    std::error_code fsEc;
    std::filesystem::create_directories(destinationDir, fsEc);

    lt::add_torrent_params atp;
    lt::error_code ltEc;

    if (source.rfind("magnet:", 0) == 0) {
        atp = lt::parse_magnet_uri(source, ltEc);
        if (ltEc) return nullptr;
    } else {
        try {
            atp = lt::load_torrent_file(source);
        } catch (const std::exception&) {
            return nullptr;
        }
        if (!atp.ti || !atp.ti->is_valid()) return nullptr;
    }

    // Resume from saved state (pieces, file priorities, totals) when we have it.
    {
        std::string dir;
        {
            std::lock_guard<std::mutex> lock(m_impl->mutex);
            dir = m_impl->resumeDir;
        }
        const lt::info_hash_t ih = atp.ti ? atp.ti->info_hashes() : atp.info_hashes;
        if (!dir.empty() && ih.has_v1() | ih.has_v2()) {
            std::ifstream in(ResumeFile(dir, ih), std::ios::binary);
            if (in) {
                std::vector<char> buf((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
                lt::error_code rec;
                lt::add_torrent_params resumed = lt::read_resume_data(buf, rec);
                if (!rec) {
                    if (!resumed.ti && atp.ti) resumed.ti = atp.ti;
                    resumed.flags = atp.flags;
                    atp = std::move(resumed);
                }
            }
        }
    }

    atp.save_path = destinationDir;
    {
        const TorrentSessionSettings s = CurrentSettings();
        if (!s.pex) atp.flags |= lt::torrent_flags::disable_pex;
        atp.max_connections = (std::max)(2, s.maxPeersPerTorrent);
    }
    // libtorrent adds torrents paused + auto-managed and lets its queue start them. We
    // manage start/pause ourselves (so a user pause sticks), so set the state explicitly.
    atp.flags &= ~lt::torrent_flags::auto_managed;
    {
        const TorrentSessionSettings s = CurrentSettings();
        const bool queued = s.activeLimit > 0 || s.activeDownloads > 0;
        if (autoStart && queued) {
            atp.flags |= lt::torrent_flags::auto_managed; // the queue starts it
        } else if (autoStart) {
            atp.flags &= ~lt::torrent_flags::paused;
        } else {
            atp.flags |= lt::torrent_flags::paused;
        }
    }

    lt::torrent_handle handle;
    try {
        handle = m_impl->session.add_torrent(std::move(atp));
    } catch (const std::exception&) {
        return nullptr;
    }

    if (!handle.is_valid()) return nullptr;

    std::lock_guard<std::mutex> lock(m_impl->mutex);
    int id = m_impl->nextId++;

    auto task = std::shared_ptr<TorrentTask>(new TorrentTask(id, source, destinationDir));
    task->m_impl->handle = handle;
    m_impl->tasks.push_back(task);

    return task;
}

std::vector<std::shared_ptr<TorrentTask>> TorrentManager::GetTorrents() {
    std::lock_guard<std::mutex> lock(m_impl->mutex);
    return m_impl->tasks;
}

std::shared_ptr<TorrentTask> TorrentManager::FindTorrent(int id) {
    std::lock_guard<std::mutex> lock(m_impl->mutex);
    auto it = std::find_if(m_impl->tasks.begin(), m_impl->tasks.end(),
        [id](const std::shared_ptr<TorrentTask>& t) { return t->GetId() == id; });
    return it != m_impl->tasks.end() ? *it : nullptr;
}

void TorrentManager::RemoveTorrent(int id, bool deleteFiles) {
    std::lock_guard<std::mutex> lock(m_impl->mutex);
    auto it = std::find_if(m_impl->tasks.begin(), m_impl->tasks.end(),
        [id](const std::shared_ptr<TorrentTask>& t) { return t->GetId() == id; });

    if (it != m_impl->tasks.end()) {
        if ((*it)->m_impl && (*it)->m_impl->handle.is_valid()) {
            if (!m_impl->resumeDir.empty()) {
                std::error_code rmEc;
                std::filesystem::remove(ResumeFile(m_impl->resumeDir, (*it)->m_impl->handle.info_hashes()), rmEc);
            }
            if (deleteFiles) {
                m_impl->session.remove_torrent((*it)->m_impl->handle, lt::session::delete_files);
            } else {
                m_impl->session.remove_torrent((*it)->m_impl->handle);
            }
        }
        m_impl->tasks.erase(it);
    }
}

void TorrentManager::SetResumeDir(const std::string& dir) {
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::lock_guard<std::mutex> lock(m_impl->mutex);
    m_impl->resumeDir = dir;
}

int TorrentManager::SaveResumeData(int timeoutMs) {
    std::lock_guard<std::mutex> resumeLock(m_impl->resumeMutex);
    std::string dir;
    std::vector<lt::torrent_handle> handles;
    {
        std::lock_guard<std::mutex> lock(m_impl->mutex);
        dir = m_impl->resumeDir;
        for (auto& t : m_impl->tasks) {
            if (t->m_impl && t->m_impl->handle.is_valid()) handles.push_back(t->m_impl->handle);
        }
    }
    if (dir.empty()) return 0;

    int outstanding = 0;
    for (auto& h : handles) {
        if (h.need_save_resume_data()) {
            h.save_resume_data(lt::torrent_handle::save_info_dict);
            ++outstanding;
        }
    }

    int written = 0;
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeoutMs);
    while (outstanding > 0 && std::chrono::steady_clock::now() < deadline) {
        if (!m_impl->session.wait_for_alert(std::chrono::milliseconds(200))) continue;
        std::vector<lt::alert*> alerts;
        m_impl->session.pop_alerts(&alerts);
        for (lt::alert* a : alerts) {
            if (auto* rd = lt::alert_cast<lt::save_resume_data_alert>(a)) {
                --outstanding;
                std::vector<char> buf = lt::write_resume_data_buf(rd->params);
                const lt::info_hash_t ih = rd->params.ti ? rd->params.ti->info_hashes() : rd->params.info_hashes;
                std::ofstream out(ResumeFile(dir, ih), std::ios::binary | std::ios::trunc);
                if (out) {
                    out.write(buf.data(), static_cast<std::streamsize>(buf.size()));
                    ++written;
                }
            } else if (lt::alert_cast<lt::save_resume_data_failed_alert>(a)) {
                --outstanding;
            }
        }
    }
    return written;
}

void TorrentManager::PauseAll() {
    std::lock_guard<std::mutex> lock(m_impl->mutex);
    for (auto& t : m_impl->tasks) t->Pause();
}

void TorrentManager::ResumeAll() {
    std::lock_guard<std::mutex> lock(m_impl->mutex);
    for (auto& t : m_impl->tasks) t->Resume();
}

std::string CreateTorrentFile(const TorrentCreateOptions& o) {
    try {
        namespace fsys = std::filesystem;
        const fsys::path src(o.sourcePath);
        std::error_code ec;
        if (!fsys::exists(src, ec)) return "The file or folder doesn't exist.";

        std::vector<lt::create_file_entry> files = lt::list_files(src.string());
        if (files.empty()) return "There are no files to put in the torrent.";

        const int pieceSize = o.pieceSizeKiB > 0 ? o.pieceSizeKiB * 1024 : 0;
        lt::create_torrent ct(std::move(files), pieceSize);
        int tier = 0;
        for (const auto& t : o.trackers) {
            if (!t.empty()) ct.add_tracker(t, tier++);
        }
        for (const auto& w : o.webSeeds) {
            if (!w.empty()) ct.add_url_seed(w);
        }
        if (!o.comment.empty()) ct.set_comment(o.comment.c_str());
        ct.set_creator("1nternet Downloader");
        ct.set_priv(o.isPrivate);

        lt::error_code hashEc;
        lt::set_piece_hashes(ct, src.parent_path().string(), hashEc);
        if (hashEc) return "Hashing failed: " + hashEc.message();

        std::vector<char> buf = ct.generate_buf();
        std::ofstream out(o.outputFile, std::ios::binary | std::ios::trunc);
        if (!out) return "Can't write " + o.outputFile;
        out.write(buf.data(), static_cast<std::streamsize>(buf.size()));
        return out ? std::string() : "Writing the .torrent file failed.";
    } catch (const std::exception& e) {
        return std::string("Creating the torrent failed: ") + e.what();
    }
}

} // namespace torrent
} // namespace idr
