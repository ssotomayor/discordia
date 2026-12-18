import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import type { ReactNode } from "react";
import InView from "@/components/InView";
import Reveals from "@/components/Reveals";
import SiteFooter from "@/components/SiteFooter";
import SiteNav from "@/components/SiteNav";
import "./globals.css";
import "./showcase.css";

const display = localFont({
  src: "./fonts/fredoka.woff2",
  variable: "--font-display",
  weight: "300 700",
  display: "swap",
});
const body = localFont({
  src: "./fonts/figtree.woff2",
  variable: "--font-body",
  weight: "300 900",
  display: "swap",
});
const mono = localFont({
  src: "./fonts/jetbrainsmono.woff2",
  variable: "--font-mono",
  weight: "400 700",
  display: "swap",
});

const description =
  "A Discord alternative you host yourself, where your keypair is your account. Text and voice, screen sharing, bots, roles, and DMs no server can read.";

export const metadata: Metadata = {
  metadataBase: new URL("https://usegromi.xyz"),
  title: "Gromi",
  description,
  openGraph: {
    title: "Gromi",
    description,
    url: "https://usegromi.xyz",
    siteName: "Gromi",
    type: "website",
    images: [{ url: "/og.png", width: 1200, height: 630, alt: "Gromi" }],
  },
  twitter: { card: "summary_large_image", title: "Gromi", description, images: ["/og.png"] },
  icons: { icon: "/icon.svg", apple: "/apple-touch-icon.png" },
};

export const viewport: Viewport = {
  themeColor: "#1C1220",
  colorScheme: "dark",
};

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en" className={`${display.variable} ${body.variable} ${mono.variable}`}>
      <body>
        <a className="skip button-sm" href="#main">
          Skip to content
        </a>
        <SiteNav />
        {children}
        <SiteFooter />
        <Reveals />
        <InView />
      </body>
    </html>
  );
}
