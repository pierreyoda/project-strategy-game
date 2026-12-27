import { WIDTH, HEIGHT, T, wave, fade, wrap } from "./common";
export const labels = ["New Game", "Planet Generator", "Settings", "Quit"];
export function createOverlay(canvas: HTMLCanvasElement) {
  const c = canvas.getContext("2d")!;
  c.setTransform(canvas.width / WIDTH, 0, 0, canvas.height / HEIGHT, 0, 0);
  c.lineJoin = "round";
  c.lineCap = "round";
  const { cos } = Math;
  function path(d: string, col: string, w = 0) {
    const p = new Path2D(d);
    if (w) {
      c.lineWidth = w;
      c.strokeStyle = col;
      c.stroke(p);
    } else {
      c.fillStyle = col;
      c.fill(p);
    }
  }
  function spot(x: number, y: number, r: number, color: string, a: number) {
    c.globalAlpha = a;
    c.fillStyle = color;
    c.beginPath();
    c.arc(x, y, r, 0, T);
    c.fill();
    c.globalAlpha = 1;
  }
  const lights: Record<string, HTMLCanvasElement> = {};
  function glow(x: number, y: number, r: number, col: string, a: number, sy = 1) {
    if (!lights[col]) {
      const e = document.createElement("canvas");
      e.width = e.height = 128;
      const l = e.getContext("2d")!;
      const g = l.createRadialGradient(64, 64, 0, 64, 64, 64);
      g.addColorStop(0, col);
      g.addColorStop(0.32, col + "77");
      g.addColorStop(1, col + "00");
      l.fillStyle = g;
      l.fillRect(0, 0, 128, 128);
      lights[col] = e;
    }
    c.globalAlpha = a;
    c.drawImage(lights[col], x - r, y - r * sy, 2 * r, 2 * r * sy);
    c.globalAlpha = 1;
  }
  function line(x: number, y: number, x1: number, y1: number, w: number, col: string, a: number) {
    c.globalAlpha = a;
    c.strokeStyle = col;
    c.lineWidth = w;
    c.beginPath();
    c.moveTo(x, y);
    c.lineTo(x1, y1);
    c.stroke();
    c.globalAlpha = 1;
  }
  const road = document.createElementNS("http://www.w3.org/2000/svg", "path");
  road.setAttribute("d", "M667 584 L744 569 Q798 529 847 564 C905 556 944 557 855 522");
  const miles = road.getTotalLength();
  function truck(t: number) {
    const f = wrap(t + 0.08),
      d = miles * f,
      p = road.getPointAtLength(d),
      q = road.getPointAtLength(d + 1);
    c.save();
    c.translate(p.x, p.y);
    c.scale(1, 0.67);
    c.rotate(Math.atan2((q.y - p.y) / 0.67, q.x - p.x));
    c.globalAlpha = Math.min(1, f * 28, (1 - f) * 28);
    c.fillStyle = "#35383e";
    c.fillRect(-6, -2, 12, 6);
    c.fillStyle = "#d2dbe1";
    c.fillRect(-5, -4, 9, 5);
    c.fillStyle = "#28768c";
    c.fillRect(1, -4, 2, 5);
    glow(7, 0, 10, "#ffb35d", 0.5);
    spot(5, 0, 1.3, "#fffbc8", 0.95);
    c.restore();
  }
  function flag(x: number, y: number, s: number, t: number) {
    c.save();
    c.translate(x, y);
    c.scale(s, s);
    const ribbon = (x: number, u: number) =>
      6.1 + 0.08 * x + (0.6 + 0.055 * x) * wave(x / 35 - t * 4) + u * (12 - 0.14 * x + 1.6 * wave(x / 32 - 4 * t));
    for (let j = 0; j < 7; j++) {
      c.beginPath();
      for (let x = 0; x <= 50; x++) c.lineTo(x, ribbon(x, j / 7));
      for (let x = 50; x >= 0; x--) c.lineTo(x, ribbon(x, (j + 1) / 7));
      c.closePath();
      const g = c.createLinearGradient(0, 0, 50, 0);
      for (let n = 0; n <= 12; n++) {
        const v = 49 + 7 * cos(n * 0.77 - 4 * t * T) - j * 1.52;
        g.addColorStop(n / 12, "hsl(35 92% " + v + "%)");
      }
      c.fillStyle = g;
      c.fill();
      c.strokeStyle = g;
      c.lineWidth = 0.85;
      c.stroke();
    }
    c.restore();
  }

  function animate(t: number) {
    c.clearRect(0, 193, WIDTH, 517);
    truck(t);
    flag(870, 234, 1, t);
    flag(752, 349, 0.68, wrap(t + 0.04));
    flag(941, 349, 0.73, wrap(t + 0.09));
    // Distant swifts, silhouetted over the sunlit ridge.
    for (let i = 0; i < 4; i++) {
      const u = wrap(t + 0.3),
        x = 241 + u * 329 - i * 12,
        y = 312 - 79 * u + 10 * wave(u) + [0, -6, 5, -11][i],
        dy = 2.7 * wave(31 * t + i * 0.34);
      const a = fade(u) * 0.8;
      line(x - 4, y + dy, x, y, 0.95, "#233348", a);
      line(x, y, x + 4, y + dy * 0.8, 0.95, "#233348", a);
    }
  }
  const letters: Record<string, [string, number]> = {
    A: ["M0 88L53 0 106 88 85 81 53 28 21 81Z", 106],
    S: ["M84 8L72 23H22L17 28V34L22 39H71L84 52V67L68 82H0L12 67H62L67 62V57L63 53H14L0 39V23L15 8Z", 84],
    T: ["M10 8H94L82 23H52V82H35V23H0Z", 94],
    E: ["M0 8H83L71 23H17V38H71L60 52H17V67H83L71 82H0Z", 83],
    R: ["M0 8H67L82 23V42L68 56H57L84 82H61L25 44H60L65 39V28L60 23H17V82H0Z", 84],
  };
  function logo() {
    c.save();
    c.translate(835, 109);
    c.scale(0.87, 0.87);
    c.translate(-369, -44);
    let x = 0;
    for (const l of "ASTERRA") {
      const [d, w] = letters[l];
      c.save();
      c.translate(x, 0);
      path(d, "#edf3f4");
      if (l === "A") path("M40 69L53 49 66 69Z", "#6cc8db");
      c.restore();
      x += w + 16;
    }
    c.restore();
    c.save();
    c.translate(835.5, 42);
    path("M0 -16L3 -3 15 0 3 3 0 16 -3 3 -15 0 -3 -3Z", "#92dce9");
    for (const s of [-1, 1]) line(27 * s, 0, 124 * s, 0, 1.1, "#699dad", 0.64);
    c.restore();
  }
  const icons = [
    "M-8 -12L12 0 -8 12Z",
    "M0 -14L12 -7V7L0 14 -12 7V-7Z M-12 -7L0 0 12 -7M0 0V14",
    "M-12 -9H-6M1 -9H12M-12 0H3M10 0H12M-12 9H-6M1 9H12 M-6 -9a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1 -7 0M3 0a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1 -7 0M-6 9a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1 -7 0",
    "M0 -14V-1M-7 -10A12 12 0 1 0 7 -10",
  ];
  function ui(selected: number, pressed: number) {
    c.clearRect(0, 0, WIDTH, 190);
    c.clearRect(0, 810, WIDTH, 130);
    logo();
    const x0 = 272,
      y = 819;
    c.save();
    c.translate(x0, y);
    const bar = "M13 0H1127V50L1114 63H0V13Z";
    path(bar, "#0c1b2bed");
    path(bar, "#476479", 1.25);
    let x = 0;
    const names = labels.map((label) => label.toUpperCase());
    c.font = "700 24px Rajdhani";
    c.letterSpacing = "1.45px";
    c.textBaseline = "middle";
    names.forEach((name, i) => {
      const w = [274, 361, 274, 218][i],
        active = i === selected,
        ink = active ? "#081f2c" : "#d8e4ed";
      if (i > 0) line(x, 13, x, 50, 1, "#45647b", 0.65);
      if (active) {
        c.save();
        c.translate(x + 4, 4);
        path("M10 0H" + (w - 8) + "V45L" + (w - 18) + " 55H0V10Z", pressed === i ? "#48899f" : "#65c5d9");
        c.restore();
      }
      const l = x + (w - c.measureText(name).width - 41) / 2;
      c.save();
      c.translate(l + 13, 31);
      c.scale(0.87, 0.87);
      path(icons[i], active ? ink : "#94b6c7", 2.2);
      c.restore();
      c.fillStyle = ink;
      c.fillText(name, l + 41, 33.6);
      x += w;
    });
    c.restore();
  }
  return { animate, ui };
}
