# RIDE Brand Identity

This document defines the solid light-orange visual identity and asset set for **RIDE** (**Rapid Internet Download Engine**).

> [!NOTE]
> The RIDE name, geometric mark recoloring, and brand assets are documented for open-source consistency only and do not imply trademark registration or clearance.

## Logo Assets

All marks preserve the original geometric download symbol without gradients, drop shadows, outer glows, or bevel effects.

| Asset | Purpose | Location |
| --- | --- | --- |
| Website & default mark (SVG) | Scalable flat symbol (`#FF9E44` + `#D96B16`) | [`site/public/logo.svg`](../site/public/logo.svg), [`site/public/brand/ride-mark.svg`](../site/public/brand/ride-mark.svg) |
| Light-surface mark (SVG) | Higher-contrast tray (`#C95B0C`) for bright backgrounds | [`site/public/brand/ride-mark-light.svg`](../site/public/brand/ride-mark-light.svg) |
| Dark-surface mark (SVG) | Peach tray (`#FFD2A6`) for dark backgrounds | [`site/public/brand/ride-mark-dark.svg`](../site/public/brand/ride-mark-dark.svg) |
| Horizontal lockup — light (SVG) | Mark + `RIDE` wordmark + full name for light surfaces | [`site/public/brand/ride-lockup-light.svg`](../site/public/brand/ride-lockup-light.svg) |
| Horizontal lockup — dark (SVG) | Mark + `RIDE` wordmark + full name for dark surfaces | [`site/public/brand/ride-lockup-dark.svg`](../site/public/brand/ride-lockup-dark.svg) |
| Raster marks (PNG) | Exports at `512px`, `256px`, and `128px` | [`site/public/brand/ride-mark-512.png`](../site/public/brand/ride-mark-512.png), [`site/public/logo.png`](../site/public/logo.png) |
| Open Graph banner (`1200x630` PNG) | Social / link preview card | [`site/public/brand/ride-og.png`](../site/public/brand/ride-og.png) |
| Favicons & app icons | Website ICO, desktop ICO/SVG/PNG, browser extension & Android icons | [`site/public/favicon.ico`](../site/public/favicon.ico), [`core/assets/icons/`](../core/assets/icons/) |

## Color Palette

Use flat solid colors only. Do not apply CSS gradients, SVG gradients, or glow filters to brand surfaces or icons.

| Token | Hex | Usage |
| --- | --- | --- |
| Primary Light Orange | `#FF9E44` | Arc, download arrow, primary buttons (`--primary`), focus rings (`--ring`) |
| Deep Orange Accent | `#D96B16` | Grounded download tray on transparent/universal icons |
| Light-Mode Text Ink Orange | `#AD4B05` | Small kicker labels, links, and inline icons on light `#FCFCFC` backgrounds (~5.4:1 WCAG AA contrast) |
| Dark-Mode Tray / Soft Peach | `#FFD2A6` | Secondary icon accent on dark surfaces |
| Button Foreground / Dark Ink | `#18120E` | Text on `#FF9E44` primary buttons (~9.1:1 contrast) and light-mode wordmark |
| Light Ink | `#FAF8F6` | Dark-mode wordmark and primary text |

## Typography

- **UI & Website Sans:** `Inter Variable` (fallback: `system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`)
- **Wordmark styling:** `RIDE` in ExtraBold (`800`), wide tracking; tagline `RAPID INTERNET DOWNLOAD ENGINE` in SemiBold (`600`) uppercase.
