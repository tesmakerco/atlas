// Pictures for the blocks: lines on a 24 by 24 grid.
const GLYPH = {}, ICON = Object.fromEntries(Object.entries({
  axe: "M6 21 15 8M11 5c3-3 7-2 9 1-2 0-3 2-3 5-3 0-5-1-6-3z", bell: "M6 17V11a6 6 0 0 1 12 0v6l2 2H4zM10 21h4", bolt: "M13 2 5 14h6l-1 8 9-13h-6z", book: "M12 6C9 4 6 4 3 5v14c3-1 6-1 9 1 3-2 6-2 9-1V5c-3-1-6-1-9 1zM12 6v14",
  box: "M12 3 21 8v9l-9 5-9-5V8zM3 8l9 5 9-5M12 13v9", branch: "M7 8v8M7 8a2.5 2.5 0 1 0-.1 0M7 21a2.5 2.5 0 1 0-.1 0M17 10a2.5 2.5 0 1 0-.1 0M17 10c0 4-4 5-9 6", brush: "M20 4 11 13M11 13c-3-1-5 1-5 4 0 2-2 3-3 3 4 2 10 1 10-4z", bulb: "M9 18h6M10 21h4M9 18c0-3-4-4-4-9a7 7 0 0 1 14 0c0 5-4 6-4 9",
  burst: "M12 2l2 6 6-3-3 6 5 2-5 2 2 6-6-3-2 5-2-5-6 2 3-6-5-2 6-2-3-5 6 3z", calendar: "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5M8 14h3M13 14h3", chat: "M3 5h18v12h-9l-5 4v-4H3zM8 11h.1M12 11h.1M16 11h.1", check: "M4 13l5 6L20 5", chip: "M6 6h12v12H6zM10 10h4v4h-4zM9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4",
  clock: "M12 3a9 9 0 1 0 .1 0M12 7v5l4 3", cloud: "M7 19a4 4 0 0 1 0-9 6 6 0 0 1 11-1 5 5 0 0 1 0 10z", code: "M8 6 2 12l6 6M16 6l6 6-6 6M14 4l-4 16", disk: "M4 6c0-4 16-4 16 0v12c0 4-16 4-16 0zM4 6c0 4 16 4 16 0M4 12c0 4 16 4 16 0", door: "M6 21V3h12v18M3 21h18M14 12h.1", down: "M12 3v12M7 10l5 5 5-5M4 20h16", drop: "M12 3c4 6 6 8 6 12a6 6 0 0 1-12 0c0-4 2-6 6-12z",
  eye: "M2 12c5-8 15-8 20 0-5 8-15 8-20 0zM12 9a3 3 0 1 0 .1 0", film: "M3 5h18v14H3zM7 5v14M17 5v14M3 10h4M3 14h4M17 10h4M17 14h4", folder: "M3 6h6l2 3h10v11H3z", gear: "M12 8a4 4 0 1 0 .1 0M12 2v4M12 18v4M2 12h4M18 12h4M5 5l3 3M16 16l3 3M19 5l-3 3M8 16l-3 3", globe: "M12 3a9 9 0 1 0 .1 0M3 12h18M12 3c-5 5-5 13 0 18M12 3c5 5 5 13 0 18",
  hand: "M8 13V5a1.500 1.500 0 0 1 3 0v6-8a1.500 1.500 0 0 1 3 0v8-6a1.500 1.500 0 0 1 3 0v9c0 5-2 7-6 7-3 0-4-2-7-7 1-2 3-1 4 0z", heart: "M12 20C5 15 3 12 3 9a4.500 4.500 0 0 1 9-1 4.500 4.500 0 0 1 9 1c0 3-2 6-9 11z", home: "M3 12 12 4l9 8M6 10v10h12V10M10 20v-6h4v6", image: "M3 5h18v14H3zM3 16l5-5 5 5 3-3 5 4M16 9h.1", key: "M8 8a4 4 0 1 0 .1 0M12 12h10M18 12v4M22 12v3",
  keyboard: "M2 7h20v11H2zM6 11h.1M10 11h.1M14 11h.1M18 11h.1M7 15h10", laptop: "M5 5h14v10H5zM2 19h20", lock: "M5 11h14v10H5zM8 11V8a4 4 0 0 1 8 0v3M12 15v2", lotus: "M12 5c4 5 4 9 0 14-4-5-4-9 0-14zM3 11c4 0 7 3 9 8M21 11c-4 0-7 3-9 8M3 11c0 5 3 8 9 8M21 11c0 5-3 8-9 8", mail: "M3 6h18v13H3zM3 7l9 7 9-7", mic: "M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0zM5 11a7 7 0 0 0 14 0M12 18v4M8 22h8", moon: "M19 15A8 8 0 1 1 10 4a7 7 0 0 0 9 11z",
  pad: "M7 7h10c4 0 5 11 2 11-2 0-2-3-4-3H9c-2 0-2 3-4 3-3 0-2-11 2-11zM8 9v4M6 11h4M16 10h.1M17 13h.1", person: "M12 4a3.500 3.500 0 1 0 .1 0M5 21c0-9 14-9 14 0z", phone: "M7 2h10v20H7zM11 19h2", pin: "M12 22c-5-6-7-9-7-12a7 7 0 0 1 14 0c0 3-2 6-7 12zM12 8a2 2 0 1 0 .1 0", play: "M7 4l13 8-13 8z", power: "M12 3v9M7 6a8 8 0 1 0 10 0", pulse: "M2 12h5l3-8 4 16 3-8h5",
  screen: "M3 4h18v12H3zM9 21h6M12 16v5", search: "M10 4a6.500 6.500 0 1 0 .1 0M15 15l6 6", send: "M3 11 21 4l-6 17-4-7zM11 14l10-10", server: "M5 3h14v7H5zM5 14h14v7H5zM8 6.500h.1M8 17.500h.1", shield: "M12 3l8 3c0 8-2 12-8 15-6-3-8-7-8-15zM8 12l3 3 5-6", sliders: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4", snow: "M12 2v20M3 7l18 10M21 7 3 17M9 4l3 3 3-3M9 20l3-3 3 3",
  sound: "M4 9v6h4l5 5V4L8 9zM16 9c2 2 2 4 0 6M19 6c4 4 4 8 0 12", spark: "M12 2c1 7 3 9 10 10-7 1-9 3-10 10-1-7-3-9-10-10 7-1 9-3 10-10z", swap: "M4 8h15M15 4l4 4-4 4M20 16H5M9 12l-4 4 4 4", target: "M12 4a8 8 0 1 0 .1 0M12 1v6M12 17v6M1 12h6M17 12h6", wifi: "M2 9c6-6 14-6 20 0M5 13c4-4 10-4 14 0M9 17c2-2 4-2 6 0M12 21h.1", window: "M3 4h18v16H3zM3 9h18M6 6.500h.1M9 6.500h.1", worm: "M4 19c0-6 5-3 5-8s8-5 8 0v8M13 11h.1M4 19h3", bot: "M5 9h14v10H5zM12 9V5M12 5a1 1 0 1 0-.1 0M9 13v2M15 13v2M2 13v3M22 13v3", scales: "M12 4v16M7 20h10M4 7h16M4 7l-2 7h5zM20 7l-3 7h5z", broom: "M20 3l-8 8M9 9l6 6-5 6c-3 0-6-2-7-6zM7 13l4 4", signpost: "M12 3v18M8 21h8M5 5h12l3 2.500-3 2.500H5zM19 12H8l-3 2.500L8 17h11z", doc: "M5 2h10l4 4v16H5zM15 2v4h4M8 11h8M8 14h8M8 17h5", list: "M4 6h.1M4 12h.1M4 18h.1M9 6h11M9 12h11M9 18h11",
  filter: "M3 4h18l-7 9v7l-4-2v-5z", loop: "M20 12a8 8 0 0 1-14 5M4 12a8 8 0 0 1 14-5M18 3v4h-4M6 21v-4h4", stamp: "M9 3h6v5l2 5H7l2-5zM5 13h14v4H5zM5 21h14", copy: "M8 8h13v13H8zM16 8V3H3v13h5", tag: "M3 3h9l9 9-9 9-9-9zM8 8h.1", terminal: "M3 4h18v16H3zM7 9l3 3-3 3M12 15h5", plug: "M9 2v6M15 2v6M6 8h12v4a6 6 0 0 1-12 0zM12 18v4", camera: "M3 7h4l2-3h6l2 3h4v13H3zM12 10a3.500 3.500 0 1 0 .1 0", trash: "M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7", warn: "M12 3l10 18H2zM12 10v5M12 18h.1",
  history: "M4 12a8 8 0 1 0 3-6M4 4v4h4M12 8v4l3 2", layers: "M12 3l9 5-9 5-9-5zM3 12l9 5 9-5M3 16l9 5 9-5", remote: "M8 2h8v20H8zM12 6h.1M12 10a1.500 1.500 0 1 0 .1 0M10 16h.1M14 16h.1M10 19h.1M14 19h.1", tv: "M2 5h20v13H2zM8 21h8", sun: "M12 8a4 4 0 1 0 .1 0M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1 1M18 18l1 1M19 5l-1 1M6 18l-1 1", sunset: "M3 18h18M6 14a6 6 0 0 1 12 0M12 3v5M9 5l3 3 3-3M7 21h10", dice: "M4 4h16v16H4zM8 8h.1M16 8h.1M12 12h.1M8 16h.1M16 16h.1", cart: "M2 4h3l3 11h10l3-8H6M9 19.500h.1M17 19.500h.1",
  up: "M12 16V4M7 9l5-5 5 5M4 20h16", map: "M3 6l6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15M15 6v15", palette: "M12 3a9 9 0 1 0 0 18c3 0 1-4 3-5s6 1 6-4c0-5-4-9-9-9zM8 9h.1M13 7h.1M17 11h.1M7 14h.1", rope: "M5 3c10 2-6 8 4 9s6 6 10 6M19 18v3h3", battery: "M2 7h17v10H2zM22 10v4M5 10v4M9 10v4M13 10v4", music: "M8 18V5l12-2v13M8 18a2.500 2.500 0 1 1-.1-2M20 16a2.500 2.500 0 1 1-.1-2", star: "M12 3l3 6 6 1-4.500 4.500 1 6.500-5.500-3-5.500 3 1-6.500L3 10l6-1z", link: "M10 14a4 4 0 0 1 0-6l3-3a4 4 0 0 1 6 6l-2 2M14 10a4 4 0 0 1 0 6l-3 3a4 4 0 0 1-6-6l2-2",
  hourglass: "M6 3h12M6 21h12M7 3c0 6 5 6 5 9s-5 3-5 9M17 3c0 6-5 6-5 9s5 3 5 9", people: "M8 5a3 3 0 1 0 .1 0M2 20c0-8 12-8 12 0M17 7a2.500 2.500 0 1 0 .1 0M16 13c4-1 6 2 6 6"
}).map(([k, d]) => [k, new Path2D(GLYPH[k] = d)]));

const GUESS = [[/lock|gate|security|root/, "lock"], [/light|lamp/, "bulb"], [/screensaver|wallpaper|idle/, "moon"], [/film|movie|show|plex/, "film"], [/voice|speech|mic/, "mic"], [/sound|earbud|audio/, "sound"], [/game|controller|couch/, "pad"], [/phone/, "phone"], [/hub|chat|assistant/, "chat"], [/mail/, "mail"], [/home screen|launcher/, "home"], [/\btv\b/, "tv"], [/review|push/, "check"], [/cleanup|clean/, "brush"], [/guide|librar|archive|memory|drive/, "book"], [/relay|notif|message/, "bell"], [/status/, "pulse"], [/schedul|calendar/, "calendar"], [/server|setup|homelab/, "server"], [/map|atlas/, "pin"], [/explorer|folder|file/, "folder"], [/worm/, "worm"], [/desktop|window/, "window"], [/model|image/, "chip"], [/database|-db$/, "disk"]];
// ---- shapes: what a thing is, seen from its outline, around a circle of 100
const slab_ = (x, y, w, h, q) => `M${x + q} ${y}h${w - 2 * q}a${q} ${q} 0 0 1 ${q} ${q}v${h - 2 * q}a${q} ${q} 0 0 1 ${-q} ${q}h${-(w - 2 * q)}a${q} ${q} 0 0 1 ${-q} ${-q}v${-(h - 2 * q)}a${q} ${q} 0 0 1 ${q} ${-q}z`, holes_ = [-88, -44, 0, 44, 88].map(x => slab_(x - 9, -112, 18, 10, 2) + slab_(x - 9, 102, 18, 10, 2)).join("");
const FORM = Object.fromEntries(Object.entries({ // outline, lines on it, how far it reaches, how high its top is
  laptop: [slab_(-124, -102, 248, 200, 14) + "M-152 104H152L134 124H-134Z", "M-20 113H20", 1.5, 1.04],
  server: [slab_(-104, -128, 208, 256, 12), "M-104 -103H104M-104 103H104M-88 -116h26M80 -116h8M62 -116h8M-88 116h60M80 116h8", 1.32, 1.3],
  tv: [slab_(-138, -100, 276, 200, 10) + "M-16 100h32v16h36v10h-104v-10h36z", "", 1.42, 1.02],
  phone: [slab_(-101, -132, 202, 264, 30), "M-22 -117H22M-28 119H28", 1.34, 1.34],
  house: ["M0 -158L136 -54H106V102H-106V-54H-136Z", "", 1.5, 1.6],
  cloud: ["M-78 100a62 62 0 0 1 -34 -114a70 70 0 0 1 60 -82a84 84 0 0 1 142 14a60 60 0 0 1 32 112a48 48 0 0 1 -40 70z", "", 1.25, 1.0],
  folder: ["M-114 -112h78l22 22h128v196h-228z", "M-114 -86h228", 1.24, 1.14],
  page: ["M-82 -108h112l52 52v164h-164z", "M30 -108v52h52", 1.16, 1.1],
  hex: ["M0 -116L100 -58V58L0 116L-100 58V-58Z", "", 1.16, 1.18],
  disk: ["M-92 -86a92 26 0 0 1 184 0v172a92 26 0 0 1 -184 0z", "M-92 -86a92 26 0 0 0 184 0", 1.16, 1.14],
  speech: ["M-76 -102h152a34 34 0 0 1 34 34v130a34 34 0 0 1 -34 34h-66l-50 42v-42h-36a34 34 0 0 1 -34 -34v-130a34 34 0 0 1 34 -34z", "", 1.24, 1.04],
  shield: ["M0 -126L110 -92V8C110 72 52 112 0 134C-52 112 -110 72 -110 8V-92Z", "", 1.28, 1.28],
  app: [slab_(-94, -94, 188, 188, 42), "", 1.08, 0.96],
  robot: [slab_(-102, -96, 204, 192, 40), "M0 -96v-26M-102 -8h-16M102 -8h16", 1.2, 1.24],
  film: [slab_(-114, -118, 228, 236, 8), holes_, 1.26, 1.2],
  pad: ["M-66 -88H66C118 -88 132 40 122 84C112 116 74 108 56 72H-56C-74 108 -112 116 -122 84C-132 40 -118 -88 -66 -88Z", "", 1.26, 0.92],
  bulb: ["M-36 94a100 100 0 1 1 72 0v30h-72z", "M-36 108H36", 1.22, 1.1],
  book: ["M0 -86C-34 -108 -78 -108 -116 -96V92C-78 80 -34 82 0 102C34 82 78 80 116 92V-96C78 -108 34 -108 0 -86Z", "M0 -86V102", 1.24, 1.1],
  moon: ["M34 -108a110 110 0 1 0 76 130a92 92 0 0 1 -76 -130z", "", 1.14, 1.12],
  round: ["M100 0A100 100 0 1 1 -100 0A100 100 0 1 1 100 0Z", "", 1, 1.02]
}).map(([k, [a, b, c, t]]) => [k, { edge: new Path2D(a), mark: b && new Path2D(b), reach: c, top: t }]));
function pack(l, gap) { // the biggest in the middle, each next one touching two others, as near the middle as it fits
  l.sort((a, b) => b.r - a.r || a.id.localeCompare(b.id)); const done = [];
  for (const b of l) {
    if (!done.length) { b.px = b.py = 0; done.push(b); continue; }
    if (done.length === 1) { b.px = done[0].r + b.r + gap; b.py = 0; done.push(b); continue; }
    let best = null;
    for (const p of done) for (const q of done) {
      if (p === q) continue; const R1 = p.r + b.r + gap, R2 = q.r + b.r + gap, dx = q.px - p.px, dy = q.py - p.py, d = Math.hypot(dx, dy); if (d > R1 + R2 || !d) continue;
      const a = (R1 * R1 - R2 * R2 + d * d) / (2 * d), h = Math.sqrt(Math.max(0, R1 * R1 - a * a)), x = p.px + (a * dx - h * dy) / d, y = p.py + (a * dy + h * dx) / d, far = Math.hypot(x, y * 1.25);
      if ((!best || far < best[2]) && done.every(o => Math.hypot(o.px - x, o.py - y) >= o.r + b.r + gap - 1e-6)) best = [x, y, far];
    }
    [b.px, b.py] = best; done.push(b);
  }
  let x = 0, y = 0; for (let i = 0; i < 400; i++) { let f = null, m = -1; for (const o of done) { const d = Math.hypot(o.px - x, o.py - y) + o.r; if (d > m) { m = d; f = o; } } x += (f.px - x) / (i + 2); y += (f.py - y) / (i + 2); }
  for (const o of done) { o.px -= x; o.py -= y; } return Math.max(...done.map(o => Math.hypot(o.px, o.py) + o.r));
}
