import Sprite from "@/components/Sprite";

const STARS: [number, number, number][] = [
  [8, 18, 0], [20, 40, 1.2], [33, 12, 0.6], [47, 30, 2], [62, 16, 1.5], [74, 36, 0.3], [88, 22, 2.4], [94, 48, 1],
];

/** The guild banner: a small night scene with the lantern keeper out on the hill. */
export default function Banner({ height }: { height: number }) {
  return (
    <div className="banner" style={{ height }}>
      {STARS.map(([x, y, d]) => (
        <span key={x} className="banner-star twinkle" style={{ left: `${x}%`, top: `${y}%`, animationDelay: `${d}s` }} />
      ))}
      <span className="banner-moon" />
      <span className="banner-hill banner-hill-far" />
      <span className="banner-hill banner-hill-near" />
      <span className="banner-keeper">
        <Sprite name="lantern" px={2} />
      </span>
      <span className="banner-shroom banner-shroom-a">🍄</span>
      <span className="banner-shroom banner-shroom-b">🍄</span>
      <span className="banner-label">guild banner</span>
    </div>
  );
}
