"""Generates HellDeck product mockups (static HTML) that mirror the real UI layout.
Everything shown is fictional/illustrative: abstract art, made-up tracks and files."""
import os

OUT = os.path.dirname(os.path.abspath(__file__))

CSS = r"""
*{box-sizing:border-box}
body{margin:0;font-family:'Segoe UI Variable','Segoe UI',Inter,system-ui,sans-serif;color:#e8ecf3;-webkit-font-smoothing:antialiased}
.desk{position:relative;width:1920px;height:1080px;overflow:hidden;
 background:
  radial-gradient(900px 620px at 18% 22%, #ff8a5b 0%, rgba(255,138,91,0) 60%),
  radial-gradient(800px 700px at 82% 18%, #7b5cff 0%, rgba(123,92,255,0) 62%),
  radial-gradient(900px 700px at 60% 95%, #1fb6c9 0%, rgba(31,182,201,0) 60%),
  radial-gradient(700px 500px at 5% 95%, #c2366b 0%, rgba(194,54,107,0) 65%),
  linear-gradient(135deg,#2a1b4a,#151a33 55%,#0e2a36)}
.desk:after{content:"";position:absolute;inset:0;background:
  repeating-linear-gradient(115deg, rgba(255,255,255,.035) 0 2px, transparent 2px 46px)}
.panel{position:absolute;top:246px;height:774px;border-radius:16px;background:rgba(18,22,31,.80);
 border:1px solid rgba(255,255,255,.10);backdrop-filter:blur(30px) saturate(1.2);-webkit-backdrop-filter:blur(30px) saturate(1.2);
 box-shadow:0 24px 60px rgba(0,0,0,.35);z-index:2}
.card{position:absolute;left:14px;right:14px;border-radius:12px;background:rgba(255,255,255,.045);border:1px solid rgba(255,255,255,.08)}
.muted{color:#a3acbb}.dim{color:#6b7383}
.btn{display:flex;align-items:center;justify-content:center;border-radius:9px;background:rgba(255,255,255,.06);border:1px solid rgba(255,255,255,.10);font-size:12px;font-weight:600;color:#e8ecf3}
.pill{display:inline-flex;align-items:center;height:21px;padding:0 9px;border-radius:11px;font-size:11px;font-weight:600}
.bar{height:3px;border-radius:2px;background:rgba(255,255,255,.10);overflow:hidden}.bar>i{display:block;height:100%;border-radius:2px}
.lbl{font-size:10.5px;font-weight:600;letter-spacing:.04em;color:#a3acbb}
svg.i{display:block}
.tile{border-radius:14px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;font-size:13px}
.appico{width:44px;height:44px;border-radius:11px;display:flex;align-items:center;justify-content:center}
.dock{position:absolute;left:50%;transform:translateX(-50%);bottom:4px;height:44px;border-radius:14px;background:rgba(18,22,31,.86);
 border:1px solid rgba(255,255,255,.12);display:flex;align-items:center;gap:6px;padding:0 10px;z-index:3;backdrop-filter:blur(30px)}
.dk{width:36px;height:36px;border-radius:10px;display:flex;align-items:center;justify-content:center;position:relative}
.dk.on:after{content:"";position:absolute;bottom:1px;left:50%;transform:translateX(-50%);width:6px;height:3px;border-radius:2px;background:#a3acbb}
.dk.act{background:rgba(255,255,255,.10)}.dk.act:after{width:16px;background:#4f9cff}
"""

def svg(path, size=16, color="#e8ecf3", sw=1.8, fill="none", vb=24):
    return (f'<svg class="i" width="{size}" height="{size}" viewBox="0 0 {vb} {vb}" fill="{fill}" stroke="{color}" '
            f'stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round">{path}</svg>')

P = {
 "search": '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
 "gear": '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
 "dl": '<path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/>',
 "folder": '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
 "pad": '<path d="M6 11h4M8 9v4"/><circle cx="15.5" cy="10.5" r=".5"/><circle cx="17.5" cy="12.5" r=".5"/><path d="M17.3 5H6.7a4 4 0 0 0-3.9 3.4l-.8 6.1A3 3 0 0 0 7.1 17l1.6-2h6.6l1.6 2a3 3 0 0 0 5.1-2.5l-.8-6.1A4 4 0 0 0 17.3 5z"/>',
 "head": '<path d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3"/>',
 "kb": '<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>',
 "mouse": '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v4"/>',
 "prev": '<path d="M7 5v14"/><path d="m18 6-8 6 8 6z"/>',
 "next": '<path d="M17 5v14"/><path d="m6 6 8 6-8 6z"/>',
 "pause": '<path d="M8 5v14M16 5v14"/>',
 "left": '<path d="m15 18-6-6 6-6"/>', "right": '<path d="m9 18 6-6-6-6"/>',
 "down": '<path d="m6 9 6 6 6-6"/>', "up": '<path d="m18 15-6-6-6 6"/>',
 "x": '<path d="M18 6 6 18M6 6l12 12"/>',
 "note": '<path d="M9 18V6l11-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/>',
 "globe": '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
 "file": '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/>',
 "calc": '<rect x="5" y="3" width="14" height="18" rx="2"/><path d="M8 7h8M8 11h.01M12 11h.01M16 11h.01M8 15h.01M12 15h.01M16 15h.01M8 18h8"/>',
 "wifi": '<path d="M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M2 9a15 15 0 0 1 20 0"/><circle cx="12" cy="19.5" r=".6"/>',
 "vol": '<path d="M11 5 6 9H3v6h3l5 4z"/><path d="M15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/>',
 "chev_up": '<path d="m18 15-6-6-6 6"/>',
}

# Generic, original app glyphs (no real brand logos)
APPS = [
 ("Helium", "#58bcff", '<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>'),
 ("Explorer", "#facc5c", P["folder"]),
 ("Hell's Temptation", "#ff6b4a", '<path d="M12 3c1 3.5 5 5.5 5 10a5 5 0 0 1-10 0c0-2.5 1.5-3.8 2.5-5 .3 1.6 1 2.5 2 3 0-3 .5-5.5.5-8z"/>'),
 ("Sunbird", "#ffaa5a", '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>'),
 ("TikTok", "#ff5c96", '<rect x="5" y="2.5" width="14" height="19" rx="3"/><path d="m10.5 9 4 3-4 3z"/>'),
 ("LiteChat", "#5fe0a0", '<path d="M4 5h16v11H9l-5 4z"/><path d="M8 10h8"/>'),
 ("HellTunes", "#ff8a8f", P["note"]),
 ("Claude", "#e8895f", '<path d="M12 3v18M4.2 7.5l15.6 9M4.2 16.5l15.6-9"/>'),
]

def app_icon(i, size=44, glyph=22):
    name, col, path = APPS[i]
    return (f'<div class="appico" style="width:{size}px;height:{size}px;border-radius:{size*0.25:.0f}px;'
            f'background:linear-gradient(145deg,{col}33,{col}14);border:1px solid {col}55">{svg(path, glyph, col, 1.8)}</div>')

# Abstract "photos" / wallpapers as gradients
ART = [
 "radial-gradient(circle at 30% 30%,#ffd36e,transparent 55%),radial-gradient(circle at 75% 70%,#ff5f6d,transparent 60%),linear-gradient(135deg,#3a1c71,#d76d77)",
 "radial-gradient(circle at 70% 25%,#9be7ff,transparent 50%),linear-gradient(160deg,#1c3b7a,#0b1430)",
 "radial-gradient(circle at 40% 60%,#ff3d3d,transparent 55%),linear-gradient(135deg,#3b0a0a,#120404)",
 "radial-gradient(circle at 25% 75%,#7ee8a2,transparent 55%),linear-gradient(135deg,#123524,#0a1a12)",
 "conic-gradient(from 200deg at 60% 40%,#ff8a5b,#7b5cff,#1fb6c9,#ff8a5b)",
 "radial-gradient(circle at 60% 35%,#f6f0ff,transparent 45%),linear-gradient(160deg,#6d5bd0,#26215c)",
 "radial-gradient(circle at 50% 50%,#c86bff,transparent 40%),linear-gradient(135deg,#130b2b,#2a1258)",
 "linear-gradient(160deg,#3a3f4a,#16181d)",
 "radial-gradient(circle at 30% 30%,#a8b7d6,transparent 50%),linear-gradient(135deg,#232b40,#0d1018)",
]
PHONE_WALL = "radial-gradient(circle at 30% 20%,#ffb36b,transparent 45%),radial-gradient(circle at 80% 80%,#7b5cff,transparent 55%),linear-gradient(170deg,#c2366b,#2a1b4a)"

def head(title):
    return f'<!doctype html><html lang="en"><head><meta charset="utf-8"><title>{title}</title><style>{CSS}</style></head><body>'

def phone(x, y, wall=PHONE_WALL, w=48, h=100, kind="iphone", t="21:42"):
    r = {"iphone": 12, "android": 10, "tablet": 7}[kind]
    b = 3.5 if kind == "tablet" else 2.5
    cam = {
        "iphone": f'<div style="position:absolute;left:50%;top:{b-0.5}px;transform:translateX(-50%);width:18px;height:5.5px;border-radius:3px;background:#0a0c12"></div>',
        "android": f'<div style="position:absolute;left:50%;top:{b+2.2}px;transform:translateX(-50%);width:3.6px;height:3.6px;border-radius:50%;background:#0a0c12"></div>',
        "tablet": f'<div style="position:absolute;left:50%;top:1.2px;transform:translateX(-50%);width:2px;height:2px;border-radius:50%;background:#3c4250"></div>',
    }[kind]
    bar = (f'<div style="position:absolute;left:50%;bottom:6px;transform:translateX(-50%);width:{14 if kind=="android" else 18}px;height:{1.6 if kind=="android" else 2}px;border-radius:1px;background:rgba(255,255,255,.8)"></div>')
    return (f'<div style="position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px;border-radius:{r}px;background:#0a0c12;border:1.5px solid #4a5263">'
            f'<div style="position:absolute;inset:{b-1.5}px;border-radius:{r-b}px;background:{wall};overflow:hidden">'
            f'<div style="position:absolute;inset:0;background:linear-gradient(180deg,rgba(0,0,0,.28),transparent 35%)"></div></div>'
            f'{cam}<div style="position:absolute;top:{9 if kind!="android" else 7}px;width:100%;text-align:center;font-size:5.5px;font-weight:600;color:#fff;opacity:.9">Tue 1</div>'
            f'<div style="position:absolute;top:{14 if kind!="android" else 12}px;width:100%;text-align:center;font-size:14px;font-weight:600;color:#fff;text-shadow:0 1px 2px rgba(0,0,0,.35)">{t}</div>'
            f'{bar}<div style="position:absolute;right:5px;top:6px;width:4.4px;height:4.4px;border-radius:50%;background:#5fe0a0"></div></div>')

def left_panel(x=214):
    o = [f'<div class="panel" style="left:{x}px;width:400px">']
    # phone card
    o.append('<div class="card" style="top:14px;height:262px">')
    o.append(phone(10, 10))
    o.append('<div style="position:absolute;left:70px;top:10px;font-size:17px;font-weight:600">iPhone 14</div>')
    o.append('<div class="pill" style="position:absolute;right:12px;top:12px;color:#5fe0a0;background:rgba(95,224,160,.13);border:1px solid rgba(95,224,160,.38)">Ready</div>')
    o.append('<div class="muted" style="position:absolute;left:70px;top:37px;font-size:12px">Same Wi-Fi · LocalSend</div>')
    for k, lbl in enumerate(["Send files", "Photos", "Clipboard"]):
        o.append(f'<div class="btn" style="position:absolute;left:{70+k*99}px;top:63px;width:93px;height:34px">{lbl}</div>')
    o.append('<div style="position:absolute;left:12px;right:12px;top:112px;height:52px;border-radius:10px;border:1.5px dashed rgba(79,156,255,.55);background:rgba(79,156,255,.07)">'
             f'<div style="position:absolute;left:13px;top:16px">{svg(P["dl"],18,"#4f9cff")}</div>'
             '<div style="position:absolute;left:42px;top:8px;font-size:13px;font-weight:600">Drop files here to send to iPhone 14</div>'
             '<div class="muted" style="position:absolute;left:42px;top:28px;font-size:11px">Received IMG_4821.HEIC · 2.4 MB</div></div>')
    o.append('<div class="lbl" style="position:absolute;left:12px;top:176px">RECENT FROM IPHONE 14</div>')
    o.append('<div style="position:absolute;right:12px;top:172px;height:20px;padding:0 8px;border-radius:6px;background:rgba(255,255,255,.05);font-size:11px;font-weight:600;color:#a3acbb;display:flex;align-items:center">Clear</div>')
    for k in range(5):
        style = f"background:{ART[k]}" if k < 4 else "background:rgba(255,255,255,.06);display:flex;align-items:center;justify-content:center"
        inner = svg(P["folder"], 16, "#a3acbb") if k == 4 else ""
        o.append(f'<div style="position:absolute;left:{12+k*70}px;top:196px;width:64px;height:56px;border-radius:7px;{style}">{inner}</div>')
    o.append('</div>')
    # devices
    devs = [("pad", "#c9a2ff", "72%", 72, "GameSir T4n Lite"), ("head", "#5fe0a0", "64%", 64, "Headset"),
            ("kb", "#a3acbb", "Wired", None, "Keyboard"), ("mouse", "#a3acbb", "Wired", None, "Mouse")]
    for k, (ic, col, val, pct, lbl) in enumerate(devs):
        x0 = 14 + k * 95
        o.append(f'<div style="position:absolute;left:{x0}px;top:288px;width:87px;height:94px;border-radius:12px;background:rgba(255,255,255,.045);border:1px solid rgba(255,255,255,.08)">'
                 f'<div style="position:absolute;left:31px;top:10px">{svg(P[ic],24,col)}</div>'
                 f'<div style="position:absolute;top:38px;width:100%;text-align:center;font-size:{16 if pct else 13}px;font-weight:600">{val}</div>'
                 + (f'<div class="bar" style="position:absolute;left:10px;right:10px;top:63px"><i style="width:{pct}%;background:{col}"></i></div>' if pct else '')
                 + f'<div class="muted" style="position:absolute;top:72px;width:100%;text-align:center;font-size:10px">{lbl}</div></div>')
    # media
    o.append('<div class="card" style="top:394px;height:146px">'
             '<div style="position:absolute;left:12px;top:12px;width:54px;height:54px;border-radius:9px;background:radial-gradient(circle at 30% 30%,#ffd36e,transparent 50%),linear-gradient(135deg,#ff5f6d,#5b1a6e)"></div>'
             '<div style="position:absolute;left:78px;top:14px;font-size:15px;font-weight:600">Midnight Drive</div>'
             '<div class="pill" style="position:absolute;right:12px;top:16px;color:#ff8a8f;border:1px solid rgba(255,138,143,.4);background:rgba(255,138,143,.10)">HellTunes</div>'
             '<div class="muted" style="position:absolute;left:78px;top:39px;font-size:12px">Neon Avenue</div>'
             '<div class="muted" style="position:absolute;left:12px;top:76px;font-size:11px">1:42</div>'
             '<div class="bar" style="position:absolute;left:46px;right:46px;top:82px;height:4px"><i style="width:44%;background:#ff8a8f"></i></div>'
             '<div class="muted" style="position:absolute;right:12px;top:76px;font-size:11px">3:51</div>')
    for k, (ic, w) in enumerate([("prev", 44), ("pause", 56), ("next", 44)]):
        xx = [104, 158, 224][k]
        o.append(f'<div class="btn" style="position:absolute;left:{xx}px;top:98px;width:{w}px;height:36px">{svg(P[ic],15,"#e8ecf3",2)}</div>')
    o.append('</div>')
    # system
    o.append('<div class="card" style="top:552px;height:82px">')
    for k, (lbl, v) in enumerate([("CPU", 18), ("GPU", 34), ("RAM · 9.7 GB", 61)]):
        x0 = 12 + k * 121
        o.append(f'<div class="muted" style="position:absolute;left:{x0}px;top:12px;font-size:12px">{lbl}</div>'
                 f'<div style="position:absolute;left:{x0}px;top:30px;font-size:22px;font-weight:600">{v}%</div>'
                 f'<div class="bar" style="position:absolute;left:{x0}px;width:107px;top:66px"><i style="width:{v}%;background:#4f9cff"></i></div>')
    o.append('</div>')
    # running apps
    o.append('<div class="card" style="top:646px;height:114px">'
             '<div style="position:absolute;left:12px;top:10px;font-size:13px;font-weight:600">Running apps</div>'
             '<div class="dim" style="position:absolute;right:12px;top:12px;font-size:11px">Task Manager</div>')
    rows = [(0, "Helium", "1.21 GB", False), (6, "HellTunes", "312.4 MB", True)]
    for k, (ai, name, mem, armed) in enumerate(rows):
        y0 = 34 + k * 28
        end = ('<div style="position:absolute;right:10px;top:3px;width:52px;height:22px;border-radius:6px;background:#e5534b;font-size:11px;font-weight:600;display:flex;align-items:center;justify-content:center">End</div>'
               if armed else f'<div style="position:absolute;right:10px;top:3px;width:26px;height:22px;border-radius:6px;background:rgba(255,255,255,.05);display:flex;align-items:center;justify-content:center">{svg(P["x"],10,"#a3acbb",2)}</div>')
        o.append(f'<div style="position:absolute;left:0;right:0;top:{y0}px;height:28px">'
                 f'<div style="position:absolute;left:12px;top:4px">{app_icon(ai,18,11)}</div>'
                 f'<div style="position:absolute;left:38px;top:5px;font-size:12.5px">{name}</div>'
                 f'<div class="muted" style="position:absolute;right:{78 if armed else 52}px;top:6px;font-size:11px">{mem}</div>{end}</div>')
    o.append('</div></div>')
    return "".join(o)

def center_home(x=642):
    o = [f'<div class="panel" style="left:{x}px;width:624px">']
    o.append(f'<div style="position:absolute;left:22px;right:22px;top:18px;height:42px;border-radius:21px;background:rgba(255,255,255,.05);border:1px solid rgba(255,255,255,.10)">'
             f'<div style="position:absolute;left:15px;top:13px">{svg(P["search"],14,"#a3acbb",2)}</div>'
             '<div class="dim" style="position:absolute;left:42px;top:11px;font-size:14px">Search your apps — or type + to add a task</div></div>')
    o.append('<div style="position:absolute;left:22px;top:80px;font-size:14px;font-weight:600">Pinned</div>')
    o.append(f'<div style="position:absolute;right:30px;top:82px">{svg(P["gear"],14,"#a3acbb")}</div>')
    for k in range(8):
        name, col, _ = APPS[k]
        cx, cy = 22 + (k % 4) * 148, 110 + (k // 4) * 130
        hov = k == 0
        o.append(f'<div class="tile" style="position:absolute;left:{cx}px;top:{cy}px;width:136px;height:118px;background:{col}{"38" if hov else "1c"};border:1px solid {col}{"99" if hov else "59"}">'
                 f'{app_icon(k,44,24)}<div>{name}</div></div>')
    o.append('<div style="position:absolute;left:22px;right:22px;top:504px;height:1px;background:rgba(255,255,255,.07)"></div>')
    o.append('<div style="position:absolute;left:18px;top:556px;font-size:96px;font-weight:300;letter-spacing:-2px;line-height:1">21:42</div>')
    o.append('<div style="position:absolute;left:24px;top:672px;font-size:16px;font-weight:600;color:#4f9cff">Tuesday · Dec 1</div>')
    o.append('<div class="muted" style="position:absolute;left:24px;top:700px;font-size:13px">Week 49 · 30 days left this month</div>')
    cal = ['<div style="position:absolute;left:338px;top:526px;width:264px">'
           '<div style="display:flex;justify-content:space-between;align-items:center;height:20px"><span style="font-size:14px;font-weight:600">December 2026</span>'
           f'<span style="display:flex;gap:14px">{svg(P["left"],11,"#a3acbb",2)}{svg(P["right"],11,"#a3acbb",2)}</span></div>'
           '<div style="display:grid;grid-template-columns:repeat(7,1fr);margin-top:12px;font-size:11px;text-align:center" class="muted">'
           + "".join(f"<span>{d}</span>" for d in ["Mo","Tu","We","Th","Fr","Sa","Su"]) + '</div>'
           '<div style="display:grid;grid-template-columns:repeat(7,1fr);row-gap:3px;margin-top:10px;font-size:12px;text-align:center">']
    days = [30] + list(range(1, 32)) + list(range(1, 11))
    for k, d in enumerate(days[:42]):
        out_m = k == 0 or k > 31
        if k == 1:
            cal.append(f'<span style="height:27px;line-height:27px;border-radius:7px;background:#4f9cff;color:#fff;font-weight:700;margin:0 2px">{d}</span>')
        else:
            cal.append(f'<span style="height:27px;line-height:27px;color:{"#6b7383" if out_m else "#d5dbe5"}">{d}</span>')
    cal.append('</div></div>')
    o.append("".join(cal))
    o.append('</div>')
    return "".join(o)

def right_panel(x=1294):
    o = [f'<div class="panel" style="left:{x}px;width:412px">']
    # Claude usage with limits
    o.append('<div class="card" style="top:14px;height:176px">'
             '<div style="position:absolute;left:14px;top:12px;font-size:15px;font-weight:600">Claude usage</div>'
             '<div class="muted" style="position:absolute;right:14px;top:15px;font-size:11px">Max plan</div>')
    for k, (lbl, note, pct) in enumerate([("Current session", "resets in 2h 18m", 41), ("Weekly limit", "resets Thu 14:00", 63)]):
        y0 = 44 + k * 48
        o.append(f'<div style="position:absolute;left:14px;top:{y0}px;font-size:12px;color:#c4cbd6">{lbl}</div>'
                 f'<div class="muted" style="position:absolute;right:14px;top:{y0}px;font-size:12px">{note}</div>'
                 f'<div class="bar" style="position:absolute;left:14px;right:68px;top:{y0+26}px;height:6px;border-radius:3px"><i style="width:{pct}%;background:#e8895f"></i></div>'
                 f'<div style="position:absolute;right:14px;top:{y0+17}px;font-size:18px;font-weight:600;color:#f0a27e">{pct}%</div>')
    o.append('<div style="position:absolute;left:14px;top:140px;display:flex;gap:8px;font-size:11px" class="muted">'
             '<span style="background:rgba(255,255,255,.05);padding:4px 8px;border-radius:6px">1.8M tokens today</span>'
             '<span style="background:rgba(255,255,255,.05);padding:4px 8px;border-radius:6px">128 messages</span>'
             '<span style="background:rgba(255,255,255,.05);padding:4px 8px;border-radius:6px">6 sessions</span></div></div>')
    # wallpapers
    o.append('<div class="card" style="top:202px;height:330px">'
             '<div style="position:absolute;left:14px;top:12px;font-size:15px;font-weight:600">Wallpapers</div>'
             f'<div style="position:absolute;right:14px;top:9px;height:26px;padding:0 10px;border-radius:7px;background:rgba(255,255,255,.06);border:1px solid rgba(255,255,255,.10);display:flex;align-items:center;gap:8px;font-size:11px;color:#c4cbd6">Wallpapers {svg(P["down"],9,"#a3acbb",2)}</div>')
    for k in range(9):
        tx, ty = 14 + (k % 3) * 121.3, 46 + (k // 3) * 72
        sel = k == 4
        bd = "2px solid #4f9cff" if sel else "1px solid rgba(255,255,255,.12)"
        o.append(f'<div style="position:absolute;left:{tx:.1f}px;top:{ty}px;width:113px;height:64px;border-radius:8px;background:{ART[k]};border:{bd};{"box-shadow:0 0 0 3px rgba(79,156,255,.25);" if sel else ""}"></div>')
    o.append(f'<div class="btn" style="position:absolute;left:14px;top:276px;width:34px;height:30px">{svg(P["left"],12,"#e8ecf3",2)}</div>'
             '<div class="muted" style="position:absolute;left:52px;top:283px;width:44px;text-align:center;font-size:12px">1 / 4</div>'
             f'<div class="btn" style="position:absolute;left:100px;top:276px;width:34px;height:30px">{svg(P["right"],12,"#e8ecf3",2)}</div>'
             '<div style="position:absolute;right:14px;top:278px;display:flex;gap:6px;font-size:11px;color:#c4cbd6">'
             '<span style="background:rgba(255,255,255,.06);padding:6px 9px;border-radius:7px">Fill</span>'
             '<span style="background:rgba(255,255,255,.06);padding:6px 9px;border-radius:7px">Shuffle: 30 min</span></div></div>')
    # downloads
    o.append('<div class="card" style="top:544px;height:216px">'
             '<div style="position:absolute;left:14px;top:12px;font-size:15px;font-weight:600">Downloads</div>'
             '<div style="position:absolute;left:14px;top:35px;width:76px;height:2px;border-radius:1px;background:#4f9cff"></div>'
             '<div class="dim" style="position:absolute;left:108px;top:12px;font-size:15px;font-weight:600">Today</div>'
             f'<div style="position:absolute;right:14px;top:15px;display:flex;gap:5px;align-items:center;font-size:12px;font-weight:600;color:#83b8ff">{svg(P["dl"],11,"#83b8ff",2.2)}24.6 MB/s</div>')
    dls = [("Ubuntu 26.04 LTS Desktop.iso", "62%", 62, "#4f9cff", "3.84 GB / 6.20 GB  ·  18.2 MB/s  ·  2m left", False),
           ("Blender 5.1 Windows x64.zip", "88%", 88, "#4f9cff", "412 MB / 468 MB  ·  6.4 MB/s  ·  9s left", True),
           ("Big Buck Bunny 4K.mkv", "Done", 100, "#5fe0a0", "3.12 GB  ·  Completed", False)]
    for k, (name, pct, p, col, meta, tb) in enumerate(dls):
        y0 = 46 + k * 52
        tbh = ('<span style="display:inline-flex;align-items:center;height:15px;padding:0 5px;border-radius:4px;font-size:9.5px;font-weight:600;color:#facc5c;'
               'background:rgba(250,204,92,.12);border:1px solid rgba(250,204,92,.35);margin-right:8px">TB</span>') if tb else ""
        o.append(f'<div style="position:absolute;left:14px;right:14px;top:{y0}px;height:48px">'
                 f'<div style="position:absolute;left:0;top:0;font-size:13px;font-weight:600;max-width:270px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{name}</div>'
                 f'<div style="position:absolute;right:0;top:0;font-size:13px;font-weight:600;color:{col};display:flex;align-items:center">{tbh}{pct}</div>'
                 f'<div class="bar" style="position:absolute;left:0;right:0;top:22px;height:4px"><i style="width:{p}%;background:{col}"></i></div>'
                 f'<div class="muted" style="position:absolute;left:0;top:31px;font-size:11px">{meta}</div></div>')
    o.append('</div></div>')
    return "".join(o)

def dock():
    o = ['<div class="dock">']
    o.append('<div class="dk"><div style="display:flex;align-items:flex-end;gap:2px;height:18px">'
             '<i style="display:block;width:5px;height:14px;border-radius:1.5px;background:#4f9cff"></i>'
             '<i style="display:block;width:9px;height:18px;border-radius:1.5px;background:#ff6b4a"></i>'
             '<i style="display:block;width:5px;height:14px;border-radius:1.5px;background:#e8895f"></i></div></div>')
    o.append(f'<div style="width:210px;height:30px;border-radius:12px;background:rgba(255,255,255,.08);border:1px solid rgba(255,255,255,.12);display:flex;align-items:center;gap:10px;padding:0 12px;font-size:13px;color:#c4cbd6">{svg(P["search"],14,"#c4cbd6",2)}Search</div>')
    for k in range(8):
        cls = "dk act" if k == 6 else ("dk on" if k in (0, 1, 3) else "dk")
        o.append(f'<div class="{cls}">{app_icon(k,26,15)}</div>')
    o.append('<div style="width:1px;height:22px;background:rgba(255,255,255,.12);margin:0 4px"></div>')
    o.append(f'<div style="display:flex;align-items:center;gap:12px;padding:0 4px">{svg(P["chev_up"],13,"#e8ecf3",2)}{svg(P["wifi"],15,"#e8ecf3",1.8)}{svg(P["vol"],15,"#e8ecf3",1.8)}'
             '<div style="text-align:right;font-size:11px;line-height:15px"><div>21:42</div><div>01/12/2026</div></div></div>')
    o.append('</div>')
    return "".join(o)

def settings_center(x=642):
    o = [f'<div class="panel" style="left:{x}px;width:624px">']
    o.append(f'<div class="btn" style="position:absolute;left:22px;top:18px;width:34px;height:34px">{svg(P["left"],13,"#e8ecf3",2)}</div>'
             '<div style="position:absolute;left:70px;top:20px;font-size:20px;font-weight:600">Settings</div>'
             '<div class="dim" style="position:absolute;right:22px;top:30px;font-size:11px">Open config.json</div>')
    o.append('<div class="lbl" style="position:absolute;left:22px;top:72px">YOUR DEVICE</div>')
    xx = 22
    for k, lbl in enumerate(["iPhone", "iPad", "Android phone", "Android tablet"]):
        w = int(len(lbl) * 7.2 + 26)
        on = k == 0
        o.append(f'<div style="position:absolute;left:{xx}px;top:92px;height:30px;width:{w}px;border-radius:15px;display:flex;align-items:center;justify-content:center;font-size:12px;font-weight:600;'
                 f'background:{"rgba(79,156,255,.22)" if on else "rgba(255,255,255,.05)"};border:1px solid {"rgba(79,156,255,.7)" if on else "rgba(255,255,255,.10)"};color:{"#e8ecf3" if on else "#c4cbd6"}">{lbl}</div>')
        xx += w + 8
    o.append('<div class="muted" style="position:absolute;left:22px;top:144px;font-size:13px">Name</div>'
             '<div style="position:absolute;left:132px;right:22px;top:136px;height:34px;border-radius:9px;background:rgba(255,255,255,.08);border:1px solid rgba(79,156,255,.8)">'
             '<div style="position:absolute;left:12px;top:8px;font-size:13px">iPhone 14<span style="display:inline-block;width:1.5px;height:17px;background:#4f9cff;vertical-align:-3px;margin-left:1px"></span></div></div>')
    o.append('<div class="muted" style="position:absolute;left:22px;top:190px;font-size:13px">Wallpaper</div>'
             f'<div style="position:absolute;left:132px;top:178px;width:22px;height:42px;border-radius:4px;background:{PHONE_WALL}"></div>'
             '<div class="btn" style="position:absolute;left:166px;top:182px;width:150px;height:34px">Choose image…</div>'
             '<div class="btn" style="position:absolute;left:324px;top:182px;width:90px;height:34px">Remove</div>')
    o.append('<div class="lbl" style="position:absolute;left:22px;top:240px">PC WALLPAPERS</div>'
             '<div style="position:absolute;left:22px;width:410px;top:260px;height:34px;border-radius:9px;background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.08);font-size:12px;color:#c4cbd6;padding:9px 12px">D:\\Wallpapers</div>'
             '<div class="btn" style="position:absolute;right:22px;width:160px;top:260px;height:34px">Choose folder…</div>')
    o.append('<div class="lbl" style="position:absolute;left:22px;top:314px">PINNED APPS</div>')
    for k in range(8):
        y0 = 334 + k * 36
        btns = "".join(f'<div style="width:26px;height:26px;border-radius:7px;background:rgba(255,255,255,.04);display:flex;align-items:center;justify-content:center">{svg(P[g],10,"#a3acbb",2)}</div>' for g in ("up", "down", "x"))
        o.append(f'<div style="position:absolute;left:22px;right:22px;top:{y0}px;height:32px;border-radius:8px;background:rgba(255,255,255,.03)">'
                 f'<div style="position:absolute;left:8px;top:4px">{app_icon(k,24,13)}</div>'
                 f'<div style="position:absolute;left:44px;top:7px;font-size:13px">{APPS[k][0]}</div>'
                 f'<div style="position:absolute;right:4px;top:3px;display:flex;gap:4px">{btns}</div></div>')
    o.append('<div class="btn" style="position:absolute;left:22px;top:626px;width:150px;height:34px">+ Add app…</div>'
             '<div class="dim" style="position:absolute;left:184px;top:636px;font-size:11px">Click an app\'s icon to change it (a 256 px PNG looks best)</div>')
    o.append('</div>')
    return "".join(o)

def hellight_box(query, items, top=230):
    rows = len(items)
    h = 64 + 8 + rows * 48 + 10
    o = [f'<div style="position:absolute;left:620px;top:{top}px;width:680px;height:{h}px;border-radius:16px;background:rgba(18,22,31,.84);border:1px solid rgba(255,255,255,.11);'
         'backdrop-filter:blur(30px);box-shadow:0 30px 80px rgba(0,0,0,.45);z-index:4">']
    o.append(f'<div style="position:absolute;left:21px;top:23px">{svg(P["search"],18,"#4f9cff",2)}</div>'
             f'<div style="position:absolute;left:56px;top:17px;font-size:19px">{query}<span style="display:inline-block;width:1.8px;height:24px;background:#4f9cff;vertical-align:-5px;margin-left:2px"></span></div>'
             '<div style="position:absolute;left:16px;right:16px;top:64px;height:1px;background:rgba(255,255,255,.07)"></div>')
    for k, (kind, title, sub, ic) in enumerate(items):
        y0 = 72 + k * 48
        sel = k == 0
        o.append(f'<div style="position:absolute;left:8px;right:8px;top:{y0}px;height:44px;border-radius:10px;background:{"rgba(79,156,255,.22)" if sel else "transparent"}">'
                 f'<div style="position:absolute;left:14px;top:8px;width:28px;height:28px;display:flex;align-items:center;justify-content:center">{ic}</div>'
                 f'<div style="position:absolute;left:54px;top:5px;font-size:14.5px;font-weight:600">{title}</div>'
                 f'<div class="muted" style="position:absolute;left:54px;top:25px;font-size:11px">{sub}</div>'
                 f'<div style="position:absolute;right:16px;top:13px;height:18px;padding:0 7px;border-radius:9px;background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.09);font-size:10.5px;font-weight:600;color:#a3acbb;display:flex;align-items:center">{kind}</div></div>')
    o.append('</div>')
    return "".join(o)

def big_icon(color, path):
    return (f'<div style="width:28px;height:28px;border-radius:7px;background:linear-gradient(145deg,{color}40,{color}18);border:1px solid {color}66;display:flex;align-items:center;justify-content:center">{svg(path,16,color,1.8)}</div>')

def page(name, body, title):
    with open(os.path.join(OUT, name), "w") as f:
        f.write(head(title) + body + "</body></html>")

page("hub.html", f'<div class="desk">{left_panel()}{center_home()}{right_panel()}{dock()}</div>', "HellDeck")
page("settings.html", f'<div class="desk">{left_panel()}{settings_center()}{right_panel()}{dock()}</div>', "HellDeck settings")
hl_items = [
    ("App", "Blender", "App", big_icon("#ffaa5a", '<circle cx="14" cy="13" r="5"/><path d="M3 10h8M6 6l5 4"/>')),
    ("App", "Bluetooth & devices", "App", big_icon("#58bcff", '<path d="m7 7 10 10-5 4V3l5 4L7 17"/>')),
    ("File", "blender-render-final.png", "~\\Pictures\\Renders", svg(P["file"], 20, "#a3acbb")),
    ("Folder", "Blender Projects", "~\\Documents", svg(P["folder"], 20, "#facc5c")),
    ("Web", 'Search the web for "bl"', "Opens your browser", svg(P["globe"], 19, "#a3acbb")),
]
page("hellight.html", f'<div class="desk">{hellight_box("bl", hl_items)}{dock()}</div>', "Hellight")
calc_items = [("Math", "= 100", "Enter copies the result", svg(P["calc"], 19, "#4f9cff")),
              ("Web", 'Search the web for "12*8+4"', "Opens your browser", svg(P["globe"], 19, "#a3acbb"))]
page("hellight-calc.html", f'<div class="desk">{hellight_box("12*8+4", calc_items)}{dock()}</div>', "Hellight math")

# device variants strip
def device_card(x, kind, name, sub):
    w, h = (74, 98) if kind == "tablet" else (48, 100)
    tx = 10 + w + 12
    return (f'<div style="position:absolute;left:{x}px;top:20px;width:372px;height:124px;border-radius:12px;background:rgba(18,22,31,.86);border:1px solid rgba(255,255,255,.10)">'
            + phone(10, 12 + (100 - h) / 2, w=w, h=h, kind=kind) +
            f'<div style="position:absolute;left:{tx}px;top:14px;font-size:17px;font-weight:600">{name}</div>'
            '<div class="pill" style="position:absolute;right:12px;top:16px;color:#5fe0a0;background:rgba(95,224,160,.13);border:1px solid rgba(95,224,160,.38)">Ready</div>'
            f'<div class="muted" style="position:absolute;left:{tx}px;top:41px;font-size:12px">{sub}</div>'
            + "".join(f'<div class="btn" style="position:absolute;left:{tx + k*((360-tx)//3)}px;top:70px;width:{(360-tx)//3-6}px;height:34px">{l}</div>' for k, l in enumerate(["Send files", "Photos", "Clipboard"]))
            + '</div>')

page("devices.html", '<div class="desk" style="width:1600px;height:164px">'
     + device_card(20, "iphone", "iPhone 14", "Same Wi-Fi · LocalSend")
     + device_card(412, "tablet", "iPad", "Same Wi-Fi · LocalSend")
     + device_card(804, "android", "Pixel 9", "Same Wi-Fi · LocalSend")
     + device_card(1196, "tablet", "Galaxy Tab", "Same Wi-Fi · LocalSend")
     + '</div>', "Devices")
print("ok")
