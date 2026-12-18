import { seeded } from "@/lib/seeded";

type Pine = [x: number, base: number, tip: number];

const FAR: Pine[] = [[90, 120, 48], [140, 114, 22], [620, 98, 16], [1040, 106, 28], [1100, 100, 2], [1350, 114, 42]];
const MID: Pine[] = [[40, 202, 90], [240, 186, 94], [300, 192, 70], [1180, 178, 66], [1250, 174, 32], [1400, 180, 78]];
const TOADSTOOLS: [x: number, ground: number, scale: number, cap: string][] = [
  [560, 252, 1.3, "#a70638"],
  [600, 254, 0.8, "#C4174E"],
  [880, 250, 1, "#a70638"],
  [1320, 258, 1.4, "#C4174E"],
  [1370, 262, 0.8, "#a70638"],
];

const n = (v: number) => Math.round(v * 100) / 100;

function pine([x, base, tip]: Pine, fill: string) {
  const h = base - tip - 2;
  const trunk = h * 0.12 + 2;
  return (
    <g key={`${x}-${base}`} fill={fill}>
      <rect x={x - 2} y={n(base - trunk)} width={4} height={n(trunk)} />
      {[0, 1, 2].map((i) => {
        const top = tip + i * h * 0.22;
        const bottom = top + h * 0.62;
        const half = h * (0.231 + i * 0.063);
        return <path key={i} d={`M${x} ${n(top)} L${n(x + half)} ${n(bottom)} L${n(x - half)} ${n(bottom)} Z`} />;
      })}
    </g>
  );
}

function toadstool([x, ground, s, cap]: (typeof TOADSTOOLS)[number]) {
  return (
    <g key={x}>
      <rect x={n(x - 3.6 * s)} y={n(ground - 11 * s)} width={n(7.2 * s)} height={n(11 * s)} rx={n(2 * s)} fill="#E9D7BE" />
      <path d={`M${n(x - 11 * s)} ${n(ground - 10 * s)} Q${x} ${n(ground - 25 * s)} ${n(x + 11 * s)} ${n(ground - 10 * s)} Z`} fill={cap} />
      <circle cx={n(x - 4 * s)} cy={n(ground - 15.6 * s)} r={n(1.4 * s)} fill="#FFF2DD" />
      <circle cx={n(x + 3.6 * s)} cy={n(ground - 13.6 * s)} r={n(1.2 * s)} fill="#FFF2DD" />
      <circle cx={n(x + 0.4 * s)} cy={n(ground - 19 * s)} r={n(s)} fill="#FFF2DD" />
    </g>
  );
}

function stars() {
  const r = seeded(7);
  const sizes = [0.7, 0.9, 1.1, 1.4];
  return Array.from({ length: 90 }, (_, i) => {
    const twinkles = r() < 1 / 3;
    return (
      <circle
        key={i}
        className={twinkles ? "twinkle" : undefined}
        cx={Math.round(r() * 1440)}
        cy={Math.round(r() * 520)}
        r={sizes[Math.floor(r() * sizes.length)]}
        fill="#FFF2DD"
        opacity={n(0.25 + r() * 0.55)}
        style={twinkles ? { animationDelay: `${(r() * 5).toFixed(1)}s` } : undefined}
      />
    );
  });
}

/** The hero's night: sky and moon from the top, three hills of pines from the bottom, cropped at the sides. */
export default function NightForest() {
  return (
    <div className="night" aria-hidden="true">
      <svg className="night-sky" viewBox="0 0 1440 560" preserveAspectRatio="xMidYMin slice">
        <defs>
          <radialGradient id="moonglow">
            <stop offset="0" stopColor="#FFE9C2" stopOpacity="0.35" />
            <stop offset="1" stopColor="#FFE9C2" stopOpacity="0" />
          </radialGradient>
        </defs>
        {stars()}
        <circle cx={1210} cy={120} r={90} fill="url(#moonglow)" />
        <circle cx={1210} cy={120} r={34} fill="#FFF2DD" />
        <circle cx={1198} cy={112} r={5} fill="#EBDCC4" />
        <circle cx={1220} cy={132} r={7} fill="#EBDCC4" />
        <circle cx={1226} cy={106} r={3.5} fill="#EBDCC4" />
      </svg>
      <div className="night-glow" />
      <svg className="night-forest" viewBox="0 0 1440 340" preserveAspectRatio="xMidYMax slice">
        <path d="M0 150 C180 90 320 120 480 100 S800 70 980 110 S1290 80 1440 120 V340 H0 Z" fill="#26172c" />
        {FAR.map((p) => pine(p, "#26172c"))}
        <path d="M0 210 C200 160 380 190 560 175 S900 150 1080 185 S1300 160 1440 180 V340 H0 Z" fill="#1d2a1d" />
        {MID.map((p) => pine(p, "#1d2a1d"))}
        <path d="M0 270 C240 235 420 255 720 250 S1180 230 1440 262 V340 H0 Z" fill="#172014" />
        {Array.from({ length: 39 }, (_, i) => (
          <path key={i} d={`M${10 + i * 37} 262 l3 -10 l3 10`} fill="#2c3f22" />
        ))}
        <g className="night-house">
          <rect x={32} y={184} width={68} height={78} rx={14} fill="#E9D7BE" />
          <path d="M52 262 V232 a14 14 0 0 1 28 0 V262 Z" fill="#6b3f2a" />
          <circle cx={74} cy={247} r={2} fill="#F2C14E" />
          <circle className="lamp" cx={88} cy={206} r={8} fill="#F2C14E" />
          <circle className="lamp" cx={88} cy={206} r={18} fill="#F2C14E" opacity={0.18} />
          <path d="M-8 196 Q66 92 140 196 Q66 180 -8 196 Z" fill="#a70638" />
          <circle cx={36} cy={158} r={8} fill="#FFF2DD" />
          <circle cx={86} cy={144} r={10} fill="#FFF2DD" />
          <circle cx={112} cy={172} r={6} fill="#FFF2DD" />
          <circle cx={16} cy={182} r={5} fill="#FFF2DD" />
          <path className="smoke" d="M96 112 q6 -14 0 -28 q-6 -14 0 -28" stroke="#BBA8B8" strokeWidth={3} fill="none" opacity={0.35} />
        </g>
        {TOADSTOOLS.map(toadstool)}
      </svg>
    </div>
  );
}
