/**
 * The edit of a take recorded by `site-film.ts`: a camera that moves in on what matters, a pointer,
 * short titles and no waiting. Every frame is drawn on a canvas and handed to ffmpeg, once wide and
 * once square for phones.
 */
import { spawn, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Browser, Page } from "@playwright/test";

type Rect = { x: number; y: number; width: number; height: number };
export type Take = {
  frames: { at: number; file: string }[];
  marks: { name: string; at: number; rect: Rect }[];
};

const FPS = 30;

export type Edit = {
  /** Seconds of video. */
  length: number;
  /** Output seconds against recorded moments: between two keys time runs evenly. */
  time: [out: number, mark: string, shift: number][];
  captions: [from: number, to: number, text: string][];
  /** When a ring is drawn around the pointer. */
  clicks: number[];
  /** What the camera holds: [second, centre x, centre y, width], in pixels of the window. */
  wide: number[][];
  narrow: number[][];
  pointer: number[][];
  /** The second shown before the video plays. */
  poster: number;
};

export async function cut(
  browser: Browser,
  take: Take,
  edit: Edit,
  { out, name, site }: { out: string; name: string; site: string },
) {
  const mark = (n: string) => {
    const found = take.marks.find((m) => m.name === n);
    if (!found) throw new Error(`no mark ${n}`);
    return found;
  };
  const font = readFileSync(join(site, "../assets/fonts/Inter-SemiBold.ttf")).toString("base64");
  const shots = {
    wide: { size: { width: 1920, height: 1200 }, camera: edit.wide },
    narrow: { size: { width: 1080, height: 1080 }, camera: edit.narrow },
  };

  // When each recorded frame is shown.
  const when = edit.time.map(([t, m, shift]) => [t, mark(m).at + shift] as const);
  const recorded = (t: number) => {
    const next = Math.max(
      1,
      when.findIndex(([at]) => at >= t),
    );
    const [a, b] = [when[next - 1], when[next]] as [(typeof when)[0], (typeof when)[0]];
    return a[1] + ((t - a[0]) / (b[0] - a[0])) * (b[1] - a[1]);
  };
  for (const [shot, { size, camera }] of Object.entries(shots)) {
    const file = join(out, shot === "wide" ? name : `${name}-narrow`);
    const page = await browser.newPage({ viewport: size, deviceScaleFactor: 1 });
    await stage(page, size, font);
    // Two files from the same frames: AV1, about a fifth smaller, and H.264 for the browsers
    // without it. Each output has its own settings.
    const mp4 = ["-pix_fmt", "yuv420p", "-g", "300", "-movflags", "+faststart", "-an"];
    const encoder = spawn(
      "ffmpeg",
      [
        ...["-loglevel", "error", "-y", "-f", "image2pipe", "-framerate", String(FPS), "-i", "-"],
        ...["-c:v", "libsvtav1", "-preset", "3", "-crf", "52", "-svtav1-params", "tune=0"],
        ...[...mp4, `${file}-av1.mp4`],
        ...[
          "-c:v",
          "libx264",
          "-preset",
          "veryslow",
          "-tune",
          "animation",
          "-crf",
          "32",
          "-refs",
          "5",
        ],
        ...[...mp4, `${file}.mp4`],
      ],
      // SVT-AV1 writes its settings to stderr whatever ffmpeg's level is: errors only.
      { stdio: ["pipe", "inherit", "inherit"], env: { ...process.env, SVT_LOG: "1" } },
    );
    const closed = new Promise((ok, no) =>
      encoder.on("close", (code) => (code ? no(new Error(`ffmpeg ${code}`)) : ok(code))),
    );
    let shown = "";
    for (let i = 0; i < edit.length * FPS; i += 1) {
      const t = i / FPS;
      const at = recorded(t);
      const frame = take.frames.findLast((f) => f.at <= at) ?? take.frames[0];
      if (!frame) throw new Error("nothing was recorded");
      const source = frame.file === shown ? null : readFileSync(frame.file).toString("base64");
      shown = frame.file;
      const caption = edit.captions.find(([from, to]) => t >= from && t < to);
      const click = edit.clicks.find((c) => t >= c && t < c + 0.45);
      const jpeg = await page.evaluate((draw) => (window as never as Stage).draw(draw), {
        source,
        view: along(camera, t),
        pointer: along(edit.pointer, t),
        click: click !== undefined ? (t - click) / 0.45 : null,
        caption: caption
          ? { text: caption[2], alpha: Math.min(1, (t - caption[0]) * 5, (caption[1] - t) * 5) }
          : null,
      });
      const bytes = Buffer.from(jpeg.slice(jpeg.indexOf(",") + 1), "base64");
      if (!encoder.stdin.write(bytes)) await new Promise((ok) => encoder.stdin.once("drain", ok));
      // The still shown before the video is played.
      if (i === Math.round(edit.poster * FPS)) {
        const webp = ["-quiet", "-q", "60", "-m", "6", "-o", `${file}.webp`, "--", "-"];
        spawnSync("cwebp", webp, { input: bytes });
      }
    }
    encoder.stdin.end();
    await closed;
    await page.close();
  }
}

/** The value of keys `[time, ...numbers]` at `t`, eased between them. */
function along(keys: number[][], t: number): number[] {
  const next = keys.findIndex((k) => (k[0] as number) > t);
  if (next === -1) return (keys.at(-1) as number[]).slice(1);
  if (next === 0) return (keys[0] as number[]).slice(1);
  const [a, b] = [keys[next - 1] as number[], keys[next] as number[]];
  const p = (t - (a[0] as number)) / ((b[0] as number) - (a[0] as number));
  const eased = p < 0.5 ? 4 * p ** 3 : 1 - (-2 * p + 2) ** 3 / 2;
  return a.slice(1).map((v, i) => v + ((b[i + 1] as number) - v) * eased);
}

type Draw = {
  source: string | null;
  view: number[];
  pointer: number[];
  click: number | null;
  caption: { text: string; alpha: number } | null;
};
type Stage = { draw: (d: Draw) => Promise<string> };

/** The canvas each frame is drawn on: a backdrop, the window, the pointer and the title. */
async function stage(page: Page, size: { width: number; height: number }, font: string) {
  await page.setContent(`<body style="margin:0"><canvas></canvas>`);
  await page.evaluate(
    async ({ size, font }) => {
      const face = new FontFace("Film", `url(data:font/ttf;base64,${font})`);
      document.fonts.add(await face.load());
      const canvas = document.querySelector("canvas") as HTMLCanvasElement;
      Object.assign(canvas, size);
      const g = canvas.getContext("2d") as CanvasRenderingContext2D;
      let picture: ImageBitmap | null = null;
      const draw = async ({ source, view, pointer, click, caption }: Draw) => {
        if (source) {
          const blob = await (await fetch(`data:image/jpeg;base64,${source}`)).blob();
          picture = await createImageBitmap(blob);
        }
        const { width, height } = size;
        const [cx, cy, across] = view as [number, number, number];
        const zoom = width / across;
        const back = g.createLinearGradient(0, 0, width, height);
        back.addColorStop(0, "#17182b");
        back.addColorStop(0.55, "#0b0c10");
        back.addColorStop(1, "#1b1d3d");
        g.fillStyle = back;
        g.fillRect(0, 0, width, height);
        g.save();
        g.translate(width / 2, height / 2);
        g.scale(zoom, zoom);
        g.translate(-cx, -cy);
        // The window, with its shadow.
        g.beginPath();
        g.roundRect(0, 0, 1280, 800, 14);
        g.shadowColor = "rgb(0 0 0 / .65)";
        g.shadowBlur = 60;
        g.shadowOffsetY = 24;
        g.fillStyle = "#09090a";
        g.fill();
        g.shadowColor = "transparent";
        g.save();
        g.clip();
        g.imageSmoothingQuality = "high";
        if (picture) g.drawImage(picture, 0, 0, 1280, 800);
        g.restore();
        g.strokeStyle = "rgb(255 255 255 / .12)";
        g.lineWidth = 1;
        g.stroke();
        g.restore();
        // The pointer keeps its size on screen whatever the camera does.
        const x = width / 2 + ((pointer[0] as number) - cx) * zoom;
        const y = height / 2 + ((pointer[1] as number) - cy) * zoom;
        if (click !== null) {
          g.beginPath();
          g.arc(x, y, 14 + click * 46, 0, 7);
          g.strokeStyle = `rgb(139 144 255 / ${1 - click})`;
          g.lineWidth = 5;
          g.stroke();
        }
        g.save();
        g.translate(x, y);
        g.scale(2.1, 2.1);
        g.shadowColor = "rgb(0 0 0 / .5)";
        g.shadowBlur = 8;
        const arrow = new Path2D("M0 0l16 11.2-7.2.9 4 8-3.6 1.8-4-8.1L0 18.5z");
        g.fillStyle = "#fff";
        g.fill(arrow);
        g.shadowColor = "transparent";
        g.strokeStyle = "#111";
        g.lineWidth = 1.2;
        g.stroke(arrow);
        g.restore();
        if (caption) {
          g.globalAlpha = caption.alpha;
          g.font = "600 46px Film";
          const wide = g.measureText(caption.text).width + 76;
          const top = height - 150 + (1 - caption.alpha) * 16;
          g.beginPath();
          g.roundRect((width - wide) / 2, top, wide, 92, 46);
          g.fillStyle = "rgb(12 13 20 / .92)";
          g.fill();
          g.strokeStyle = "rgb(139 144 255 / .45)";
          g.lineWidth = 2;
          g.stroke();
          g.fillStyle = "#f4f4f8";
          g.textAlign = "center";
          g.textBaseline = "middle";
          g.fillText(caption.text, width / 2, top + 48);
          g.globalAlpha = 1;
        }
        return canvas.toDataURL("image/jpeg", 0.95);
      };
      (window as never as Stage).draw = draw;
    },
    { size, font },
  );
}
