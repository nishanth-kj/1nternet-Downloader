import Image from "next/image";

// next/image doesn't add basePath to string sources, so the GitHub Pages prefix stays here.
const prefix = process.env.NODE_ENV === "production" ? "/1nternet-Downloader" : "";

export function Logo({ size = 32, className = "" }: { size?: number; className?: string }) {
  return (
    <Image
      src={`${prefix}/logo.svg`}
      alt="1IDM"
      width={size}
      height={size}
      unoptimized
      className={`inline-block bg-transparent ${className}`.trim()}
      style={{ backgroundColor: "transparent" }}
    />
  );
}
