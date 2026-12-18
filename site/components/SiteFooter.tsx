import { GITHUB, RELEASES } from "@/lib/site";
import Walkers from "./Walkers";

const OPS = `${GITHUB}/blob/master/docs/OPS.md`;

const COLUMNS: { title: string; links: { href: string; label: string }[] }[] = [
  {
    title: "Product",
    links: [
      { href: "/#features", label: "Features" },
      { href: "/#nostr", label: "Nostr" },
      { href: "/#agents", label: "Agents" },
      { href: "/#emoji", label: "Emoji" },
      { href: "/#download", label: "Download" },
    ],
  },
  {
    title: "Run a server",
    links: [
      { href: "/#hosting", label: "Hosting" },
      { href: OPS, label: "Ops guide" },
      { href: `${OPS}#setting-up-a-box`, label: "Docker image" },
      { href: "/install.sh", label: "Install script" },
    ],
  },
  {
    title: "Project",
    links: [
      { href: GITHUB, label: "GitHub" },
      { href: RELEASES, label: "Releases" },
      { href: "/privacy/", label: "Privacy" },
      { href: "/terms/", label: "Terms" },
    ],
  },
];

export default function SiteFooter() {
  return (
    <footer className="footer" data-inview>
      <div className="wrap footer-grid">
        <div className="footer-brand">
          <a className="footer-logo" href="/">
            <img src="/icon.svg" alt="" width={36} height={36} />
            Gromi
          </a>
          <p>Chat you actually own. Made in a burrow, source on GitHub, no telemetry.</p>
          <span className="caption-2 dim">usegromi.xyz</span>
        </div>
        {COLUMNS.map((c) => (
          <nav key={c.title} className="footer-col" aria-label={c.title}>
            <p className="caption-3" aria-hidden="true">{c.title.toUpperCase()}</p>
            <ul>
              {c.links.map((l) => (
                <li key={l.label}>
                  <a href={l.href}>{l.label}</a>
                </li>
              ))}
            </ul>
          </nav>
        ))}
      </div>
      <Walkers />
    </footer>
  );
}
