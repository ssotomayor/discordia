import { REPO } from "./site";
import { catalog, downloads, type Listing, type Release } from "./catalog";
export type { Release } from "./catalog";

let pending: Promise<Release> | null = null;

async function loadCatalog(): Promise<Release> {
  const list: Listing[] = [];
  for (let page = 1; ; page++) {
    const response = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=100&page=${page}`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) throw new Error(String(response.status));
    const batch: Listing[] = await response.json();
    list.push(...batch);
    const result = catalog(list);
    if (result && (result.assets.length === downloads.length * 2 || batch.length < 100)) return result;
    if (batch.length < 100) throw new Error("No signed client downloads");
  }
}

export function latestRelease(): Promise<Release> {
  return pending ??= loadCatalog();
}

export function releaseDate(r: { published_at: string }): string {
  return new Date(r.published_at).toLocaleDateString(undefined, { year: "numeric", month: "long", day: "numeric" });
}
