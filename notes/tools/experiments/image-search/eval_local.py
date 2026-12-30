"""本地搜图实测（docs/design/image-search.md §12）：SigLIP 2 / Chinese-CLIP 跑 Gemini 实验的图片题（semantic-search-gemini-2026-12-10.md §3）
加 10 条中文找图。图片池 = han-meimei 的 118 张配图 + 43 张 macOS 头像（共 161 张），和 Gemini 实验相同。
用法：eval_local.py <imgs 目录>（里面 att/ 和 as/），输出每题名次和汇总表。"""
import json, sys, time
from pathlib import Path
import torch
from PIL import Image
from transformers import AutoModel, AutoProcessor, ChineseCLIPModel, ChineseCLIPProcessor

D = Path(sys.argv[1]); A, S = "att/", "as/"
Q = [
    ("I1", "文字找图", "a guitar", [S+"guitar.jpg"]),
    ("I2", "文字找图", "a red rose", [S+"red-rose.jpg"]),
    ("I3", "文字找图", "hand-drawn city map with deaths clustered around a water pump", [A+"snow-broad-street-redrawn-map.png", A+"snow-walking-distance-notebook.png"]),
    ("I4", "文字找图", "glass jars of blue pigment powder", [A+"pigments-reference-jars-photo.png"]),
    ("I5", "文字找图", "watercolour of cheek cells seen through a microscope", [A+"microscope-cheek-cells-watercolour-page.png"]),
    ("I6", "文字找图", "cross-section drawing of a steep oval wooden anatomy theatre", [A+"padua-theatre-section-plate.png", A+"padua-sightlines-study.png"]),
    ("I7", "文字找图", "desert cliff face full of cave openings", [A+"mogao-cliff-facade.png"]),
    ("I8", "文字找图", "企鹅", [S+"penguin.jpg"]),
    ("I9", "文字找图", "一张手绘的眼球结构示意图", [A+"haytham-eye-diagram-study-sheet.png", A+"ibn-al-haytham-eye-diagram-study.png"]),
    ("I10", "文字找图", "lightning bolt", [S+"lightning.jpg"]),
    ("X1", "图搜图", A+"ultramarine-lapis-route-map.png", [A+n for n in ["prussian-blue-trade-route-map.png", "silk-road-materia-medica-route-map.png", "merian-suriname-journey-map.png", "kangnido-framauro-sources-route-map.png"]]),
    ("X2", "图搜图", A+"microscope-onion-epidermis-page.png", [A+"microscope-cheek-cells-watercolour-page.png", A+"microscope-blood-smear-ink-page.png"]),
    ("X3", "图搜图", S+"soccer.jpg", [S+n for n in ["basketball.jpg", "baseball.jpg", "football.jpg", "tennis.jpg", "8ball.jpg", "golf.jpg", "bowling.jpg", "hockey.jpg"]]),
    ("X4", "图搜图", A+"ecorche-torso-sepia-wash-page.png", [A+n for n in ["ecorche-lower-leg-red-chalk-sheet.png", "ecorche-upper-limb-sketchbook-page.png", "fabrica-muscle-man-study-sheet.png"]]),
    ("H5", "细粒度找图", "bronze statue used for teaching acupuncture points", [A+"neijing-bronze-figure-museum-case.png"]),
    ("H6", "细粒度找图", "curve of oxygen saturation against partial pressure", [A+"oxygen-dissociation-curve-plate.png"]),
    ("H7", "细粒度找图", "照片：古代市场里的一个摊位", [A+"changan-west-market-stall-photo.png"]),
    ("H8", "细粒度找图", "ink drawing of swirling blood behind a heart valve", [A+"leonardo-sinus-vortex-study-sheet.png", A+"leonardo-valve-flow-diagram.png"]),
    ("Z1", "中文找图（新增）", "蓝色颜料瓶", [A+"pigments-reference-jars-photo.png"]),
    ("Z2", "中文找图（新增）", "斑马", [S+"zebra.jpg"]),
    ("Z3", "中文找图（新增）", "一把小提琴", [S+"violin.jpg"]),
    ("Z4", "中文找图（新增）", "向日葵", [S+"sunflower.jpg"]),
    ("Z5", "中文找图（新增）", "沙漠里布满洞窟的悬崖", [A+"mogao-cliff-facade.png"]),
    ("Z6", "中文找图（新增）", "博物馆展柜里的针灸铜人", [A+"neijing-bronze-figure-museum-case.png"]),
    ("Z7", "中文找图（新增）", "手绘的贸易路线地图", [A+n for n in ["ultramarine-lapis-route-map.png", "prussian-blue-trade-route-map.png", "silk-road-materia-medica-route-map.png", "kangnido-framauro-sources-route-map.png", "merian-suriname-journey-map.png"]]),
    ("Z8", "中文找图（新增）", "蜡做的人体解剖模型", [A+"specola-venus-wax-photo.png", A+"specola-wax-cabinet-gallery.png"]),
    ("Z9", "中文找图（新增）", "氧气解离曲线图", [A+"oxygen-dissociation-curve-plate.png"]),
    ("Z10", "中文找图（新增）", "猫头鹰", [S+"owl.jpg"]),
]
imgs = sorted([f"att/{p.name}" for p in (D/"att").iterdir()] + [f"as/{p.name}" for p in (D/"as").iterdir()])
assert len(imgs) == 161, len(imgs)
dev = "mps" if torch.backends.mps.is_available() else "cpu"

MODELS = {
    "SigLIP 2 B/16": "models/siglip2-base",
    "Chinese-CLIP B/16": "models/cclip-base",
    "SigLIP 2 L/16": "models/siglip2-large",
    "Chinese-CLIP L/14": "models/cclip-large",
}
import os
if os.environ.get("ONLY"): MODELS = {k: v for k, v in MODELS.items() if k in os.environ["ONLY"].split(",")}
def load(name):
    mid = str(Path(__file__).parent / MODELS[name])
    if "cclip" in mid:
        m, p = ChineseCLIPModel.from_pretrained(mid), ChineseCLIPProcessor.from_pretrained(mid)
        txt = lambda t: p(text=t, return_tensors="pt", padding=True)
    else:
        m, p = AutoModel.from_pretrained(mid), AutoProcessor.from_pretrained(mid)
        txt = lambda t: p(text=t, return_tensors="pt", padding="max_length", max_length=64)
    return m.eval().to(dev), p, txt

def feats(out):
    if not torch.is_tensor(out): out = out.pooler_output
    return torch.nn.functional.normalize(out.float(), dim=-1)

results = {}
for name in MODELS:
    m, p, txt = load(name)
    with torch.no_grad():
        t0 = time.time(); V = []
        for i in range(0, len(imgs), 16):
            batch = [Image.open(D/f).convert("RGB") for f in imgs[i:i+16]]
            V.append(feats(m.get_image_features(**p(images=batch, return_tensors="pt").to(dev))).cpu())
        V = torch.cat(V); img_s = (time.time() - t0) / len(imgs)
        rows = []
        for qid, cat, q, want in Q:
            if cat == "图搜图": qv = V[imgs.index(q)]
            else: qv = feats(m.get_text_features(**txt([q]).to(dev))).cpu()[0]
            order = [imgs[j] for j in torch.argsort(V @ qv, descending=True).tolist() if imgs[j] != q]
            rank = next((i + 1 for i, f in enumerate(order) if f in want), None)
            rows.append({"id": qid, "cat": cat, "query": Path(q).name if cat == "图搜图" else q, "rank": rank, "top3": [Path(f).name for f in order[:3]]})
        # CPU, one picture at a time (what a background indexer does), and one text query
        mc = m.to("cpu"); torch.set_num_threads(int(os.environ.get("THREADS", "4")))
        sample = [Image.open(D/f).convert("RGB") for f in imgs[:12]]
        mc.get_image_features(**p(images=sample[:1], return_tensors="pt"))
        t0 = time.time()
        for im in sample: mc.get_image_features(**p(images=[im], return_tensors="pt"))
        cpu_img = (time.time() - t0) / len(sample)
        mc.get_text_features(**txt(["warm up"]))
        t0 = time.time()
        for q in ["企鹅", "a red rose", "博物馆展柜里的针灸铜人", "lightning bolt"]: mc.get_text_features(**txt([q]))
        cpu_txt = (time.time() - t0) / 4
    n_img = sum(x.numel() for n_, x in m.named_parameters() if "vision" in n_)
    n_all = sum(x.numel() for x in m.parameters())
    results[name] = {"rows": rows, "ms_per_image_gpu_batched": round(img_s * 1000, 1), "ms_per_image_cpu": round(cpu_img * 1000), "ms_per_query_cpu": round(cpu_txt * 1000),
                     "params_vision_M": round(n_img / 1e6), "params_text_M": round((n_all - n_img) / 1e6)}
    del m

json.dump(results, open(Path(__file__).parent / os.environ.get("OUT", "eval-local-rows.json"), "w"), ensure_ascii=False, indent=1)
cats = ["文字找图", "图搜图", "细粒度找图", "中文找图（新增）"]
for name, r in results.items():
    print(f"\n{name}: GPU 批量 {r['ms_per_image_gpu_batched']} ms/张, CPU 单张 {r['ms_per_image_cpu']} ms, CPU 查询 {r['ms_per_query_cpu']} ms, 参数 图 {r['params_vision_M']}M 文 {r['params_text_M']}M")
    for c in cats:
        rs = [x for x in r["rows"] if x["cat"] == c]
        a1 = sum(1 for x in rs if x["rank"] and x["rank"] <= 1); a5 = sum(1 for x in rs if x["rank"] and x["rank"] <= 5)
        print(f"  {c}: @1 {a1}/{len(rs)}  @5 {a5}/{len(rs)}")
    for x in r["rows"]:
        if x["rank"] != 1: print(f"    {x['id']} {x['query']!r}: 名次 {x['rank']}，前三 {x['top3']}")
