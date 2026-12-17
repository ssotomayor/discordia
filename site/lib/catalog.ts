export const downloads = [
  "Discordia-windows-setup.exe", "Discordia-windows-portable.zip",
  "Discordia-macos-arm64.dmg", "Discordia-android-arm64.apk",
];

type Info = { tag_name: string; published_at: string; html_url: string };
type File = { name: string; browser_download_url: string; size: number };
export type Listing = Info & { draft?: boolean; assets: File[] };
export type Release = Info & { assets: (File & Info)[] };

// Keep the signature, download URL and displayed version from the same release.
export function catalog(list: Listing[]): Release | null {
  const files = new Map<string, File & Info>();
  let latest: Info | undefined;
  const number = (r: Listing) => Number(r.tag_name.split("-pre.")[1]);
  const builds = list.filter(r => !r.draft && /-pre\.\d+$/.test(r.tag_name))
    .sort((a, b) => number(b) - number(a));
  for (const { tag_name, published_at, html_url, assets } of builds) {
    const info = { tag_name, published_at, html_url };
    for (const name of downloads) {
      if (files.has(name)) continue;
      const binary = assets.find(a => a.name === name);
      const signature = assets.find(a => a.name === name + ".minisig");
      if (!binary || !signature) continue;
      latest ??= info;
      files.set(name, { ...binary, ...info });
      files.set(signature.name, { ...signature, ...info });
    }
  }
  return latest ? { ...latest, assets: [...files.values()] } : null;
}
