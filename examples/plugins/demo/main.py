#!/usr/bin/env python3
# Пример плагина: читает события из stdin (строка JSON — одно событие), пишет в stdout,
# что показать. Протокол — в начале src/plugins.rs.
import json, sys, threading, time

state = {"n": 0, "params": {}, "track": "", "ws": "", "last": ""}
lock = threading.Lock()

def send(obj):
    with lock:
        sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
        sys.stdout.flush()

def draw():
    p = state["params"]
    text = str(state["n"])
    if p.get("seconds"):
        text += " · " + time.strftime("%S")
    send({"bar": "count", "text": text, "icon": "plus", "color": "accent"})
    send({"widget": "card", "title": p.get("greeting", "привет"),
          "text": str(state["n"]),
          "lines": [l for l in [state["track"], state["ws"], state["last"]] if l],
          "value": (state["n"] % 10) / 10})

def ticker():
    while True:
        time.sleep(1)
        if state["params"].get("seconds"):
            draw()

def main():
    threading.Thread(target=ticker, daemon=True).start()
    for line in sys.stdin:  # EOF — шелл ушёл или выключил плагин
        ev = json.loads(line)
        e = ev.get("event")
        if e in ("start", "params"):
            state["params"] = ev.get("params", {})
        elif e == "click":
            state["n"] = 0 if ev.get("button") == "right" else state["n"] + 1
        elif e == "scroll":
            step = int(state["params"].get("step", "1"))
            state["n"] += step if ev.get("dir") == "up" else -step
        elif e == "track":
            state["track"] = f"♪ {ev['title']} — {ev['artist']}" if ev.get("title") else ""
        elif e == "workspace":
            state["ws"] = f"стол {ev.get('idx')}"
        elif e == "notify":
            state["last"] = f"✉ {ev.get('summary', '')}"
        elif e == "query":
            q = ev["text"]
            send({"results": q, "items": [
                {"title": f"скопировать «{q}»", "sub": "в буфер обмена", "copy": q},
                {"title": f"счётчик = {len(q)}", "sub": "длина запроса", "id": f"set:{len(q)}"},
            ]})
            continue
        elif e == "pick" and ev["id"].startswith("set:"):
            state["n"] = int(ev["id"][4:])
            send({"notify": {"title": "пример", "body": f"счётчик = {state['n']}"}})
        draw()

main()
