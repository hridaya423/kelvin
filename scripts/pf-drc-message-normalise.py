import re
import sys

UUID = r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"

try:
    text = open(sys.argv[1], encoding="utf-8", errors="replace", newline="").read()
except FileNotFoundError:
    sys.exit(0)
known = set(re.findall(UUID, open(sys.argv[2], encoding="utf-8", errors="replace").read()))
text = re.sub(r'"ids":\[[^\]]*\],', "", text)
text = re.sub(r'"took_ms":\d+', '"took_ms":0', text)
text = re.sub(r'"date": *"[^"]*"', '"date":""', text)
text = re.sub(r"\*\* Created on [^*]*\*\*", "** Created on **", text)
text = re.sub(UUID, lambda found: found.group(0) if found.group(0) in known else "RANDOM-UUID", text)
sys.stdout.buffer.write(text.encode("utf-8"))
