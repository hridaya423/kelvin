import sys
import cv2
import numpy as np

folder, out, columns = sys.argv[1], sys.argv[2], int(sys.argv[3])
names = sys.argv[4:]
tiles = []
for name in names:
    image = cv2.imread(f"{folder}/f_{int(name):04d}.png")
    cv2.putText(image, f"{int(name) / 60:.2f}s", (12, 28), cv2.FONT_HERSHEY_SIMPLEX, 0.7, (255, 255, 255), 2)
    tiles.append(image)
while len(tiles) % columns:
    tiles.append(np.zeros_like(tiles[0]))
rows = [np.hstack(tiles[i:i + columns]) for i in range(0, len(tiles), columns)]
cv2.imwrite(out, np.vstack(rows))
