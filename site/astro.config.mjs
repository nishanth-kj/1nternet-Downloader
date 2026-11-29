import { defineConfig } from "astro/config";
import sitemap from "@astrojs/sitemap";
import tailwindcss from "@tailwindcss/vite";

const isProd = process.env.NODE_ENV === "production" || process.argv.includes("build");

export default defineConfig({
  site: "https://nishanth-kj.github.io",
  base: isProd ? "/1nternet-Downloader" : "/",
  trailingSlash: "always",
  outDir: "./out",
  output: "static",
  integrations: [sitemap()],
  vite: {
    plugins: [tailwindcss()],
  },
});
