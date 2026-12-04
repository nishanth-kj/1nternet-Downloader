# Project website

This directory contains the RIDE (Rapid Internet Download Engine) static website built with Astro, TypeScript, and Tailwind CSS.

## Development

Requires Node.js 22 or newer.

```bash
npm ci
npm run dev
```

## Typecheck and build

```bash
npm run lint
npm run build
```

The static export is generated in `out/`. Deployment is managed by the repository workflow in `.github/workflows/deploy-site.yml`.

For overall project information, see the [root README](../README.md) and [project documentation](../docs/README.md).
