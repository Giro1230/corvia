# 오피스 그림 프롬프트

[DESIGN.md](../DESIGN.md) 4 · 5장의 시트를 이미지 생성 모델로 만들 때 쓰는 원본. 시트 칸 이름과 순서는 `tools/art/common.py`의 `SHEETS`와 같다. 하나를 바꾸면 둘 다 고친다.

## 순서

1. 아래 프롬프트를 그대로 넣고 생성한다. 이미지 크기는 시트마다 적힌 대로.
2. 받은 PNG를 `art/source/<시트>.png`로 저장한다. WebP나 JPEG로 받았으면 PNG로 바꾼다 (`sips -s format png 받은파일 --out art/source/o01.png`).
3. 자르기: `python3 tools/art/slice.py o01 art/source/o01.png`
4. `art/cells/o01/_preview.png`를 열어 본다 (4배 확대).
   - 마음에 안 드는 칸이 있으면 다시 생성한다. 그림을 손으로 고치지 않는다.
   - 칸이 밀렸거나 그림이 칸 경계를 넘으면 그 시트를 다시 생성한다.
5. 모든 시트를 자른 뒤 묶기: `python3 tools/art/pack.py` → `web/public/office/atlas.png` · `atlas.json`

**모든 시트는 픽셀 격자 하나를 쓴다.** 프롬프트마다 시트 전체의 픽셀 수(예: 240 × 192)를 적어서 생성 모델이 어느 칸에서나 같은 크기의 픽셀로 그리게 하고, 물건은 칸을 채우지 않고 실제 크기(칸 너비에 대한 비율)로 그리게 한다. 자르기는 칸 크기 그대로 줄여서 물건마다 배율을 바꾸지 않는다. 그래야 머그와 책상의 픽셀 굵기가 같다.

캐릭터는 **걷기 시트를 먼저** 만든다. 동작 시트를 만들 때 걷기 시트를 참고 이미지로 같이 넣고 (프롬프트에도 같은 생김새 문구가 들어간다. 그림만 주면 머리 모양이 다른 기본형 쪽으로 바뀌곤 한다), 동작 시트는 걷기 시트의 크기 비율을 그대로 쓴다 (slice.py가 알아서 맞춘다).

## 공통 문구

모든 프롬프트 끝에 붙인다.

```
Style: 16-bit pixel art, 3/4 top-down view (camera about 45 degrees above), crisp square pixels with no anti-aliasing and no blur, 1-pixel dark outline (#0b0f13), light from the upper left, limited palette. Mood: an office at night on a rainy evening, dark slate-blue shadows (#141b22, #1f2a33, #2c3a45), walnut wood (#5a3b27, #7a5236, #9c6b45), warm amber desk-lamp light (#f2c66d, #f8dc9a), cream paper (#efe7d8), plant green (#2f5e47, #4f8f6a).
Layout: a sprite sheet on a flat solid magenta background (#FF00FF) everywhere, no gradient, no shadow on the background, no floor under the objects. Equal-size square cells in an exact grid, one item in each cell standing on the bottom of its cell, centred left to right, nothing crossing into a neighbouring cell, no grid lines, no borders, no labels, no text, no numbers, no logos, no watermark.
Pixel grid: low-resolution pixel art on one coarse grid (given above), shown enlarged. Every pixel in the whole image is the same size square block, in every cell. Small things are drawn with few pixels, never with smaller pixels. Items are not stretched to fill their cells: each has its real size.
```

## B01 배경 — 1536 × 1024

방 전체를 한 장으로 생성한다 (가구 · 벽 · 바닥 시트 o01 · o02 · o03 대신, 2026-12-02). 따로 그린 물건은 크기가 서로 맞지 않아서, 한 장면 안에 같이 그려야 크기 · 시점 · 빛이 맞는다. 공통 문구의 Layout 줄은 붙이지 않는다 (마젠타 배경 · 칸이 없다). 받은 그림에서 책상 자리 · 모니터 화면 · 스탠드 · 걷는 길 좌표는 Claude가 그림을 보고 `web/public/office/room.json`에 적는다.

```
A complete pixel-art background of one office room at night, seen from a 3/4 top-down view (camera about 45 degrees above, looking at the back wall), with no people in it.
Pixel grid: the whole image is 384 by 256 pixels, enlarged 4 times with sharp square pixels; every pixel is the same size everywhere. A standing person in this room would be 32 pixels tall: draw every object at its real size next to such a person (a desk about 44 pixels wide, a monitor about 16, a mug about 4).
Room: the back wall runs along the top (about 48 pixels tall) with a long band of windows showing a rainy night city with a few lit windows, plus a round wall clock and one framed abstract picture over the lounge. No side walls; the floor fills the rest of the image to the edges.
Left two thirds: dark walnut plank floor with 8 identical office desks in 2 rows of 4, evenly spaced, all facing the back wall. On each desk, seen from the front: a computer monitor whose screen faces the viewer, a plain flat dark screen (#203040) with nothing on it; a keyboard; a small desk lamp switched off; and one small thing (a mug, papers or a small plant). An empty office chair stands in front of each desk on the viewer's side, its back towards the viewer. Leave a clear open walkway, about one person wide, in front of each row of desks, and a clear aisle running top to bottom between the desks and the lounge.
Behind the desks, near the back wall in the middle of the desk area: a small round planning table with one empty chair behind it, facing the viewer.
Right third: dark slate-blue carpet; a lounge with a two-seat sofa against the back wall facing the viewer, a low coffee table on a rug in front of it, a floor lamp switched on beside the sofa, a kitchen counter with an espresso machine and a fridge along the back wall, and lower down an armchair, a bean bag, a drinks vending machine with no text, and a tall potted plant. Leave open floor in the middle of the lounge.
Light: dark and calm, lit only by the city glow through the windows, the floor lamp and the vending machine; the desk lamps are off.
No people, no animals, no text, no letters, no numbers, no logos, no watermark, no border, no UI.
Style: 16-bit pixel art, crisp square pixels with no anti-aliasing and no blur, 1-pixel dark outline (#0b0f13), light from the upper left, limited palette: dark slate-blue shadows (#141b22, #1f2a33, #2c3a45), walnut wood (#5a3b27, #7a5236, #9c6b45), warm amber lamp light (#f2c66d, #f8dc9a), cream paper (#efe7d8), plant green (#2f5e47, #4f8f6a).
```

## O01 가구 — 5 × 4, 1280 × 1024

```
A sprite sheet of office furniture, 5 columns by 4 rows. Pixel grid: the whole sheet is 240 by 192 pixels (each cell 48 by 48 pixels), enlarged with sharp square pixels. Real sizes, as if all stood in one room next to a person 32 pixels tall (two thirds of a cell); the width of each item is given as a share of its cell's width. In this order, left to right, top to bottom:
Row 1: a wooden office desk seen from the front-left, empty top (almost the full cell width, about half the cell tall); an office chair seen from behind (3/8 of the width); the same office chair seen from the front (3/8); a computer monitor seen from the front with a plain flat dark screen (#203040), nothing on the screen (2/5); a keyboard (3/10, very flat).
Row 2: an open laptop seen from behind (3/10); a small desk lamp switched off (1/4); the same desk lamp switched on, its shade lit (1/4); a coffee mug (1/8, tiny); a small stack of papers (1/5, low).
Row 3: a small round meeting table (7/10); an office chair seen from the side (1/3); a tall wooden bookcase with books (1/2 wide, almost the full cell tall); a large potted plant (1/2); a small potted succulent (1/5).
Row 4: a small waste bin (1/5); a whiteboard on legs with a blank board (2/3); an office printer (3/8); a short filing cabinet (3/8); a water cooler (1/4 wide, two thirds of the cell tall).
```

## O02 벽 · 바닥 — 4 × 4, 1024 × 1024

```
A sprite sheet of square tiles for a top-down office, 4 columns by 4 rows, each tile filling its whole cell edge to edge so it repeats seamlessly. Pixel grid: the whole sheet is 128 by 128 pixels (each tile 32 by 32 pixels), enlarged with sharp square pixels; planks are at most 4 pixels thick. Flat colours, no soft glow, no gradients, no light spilling onto the wall:
Row 1: dark walnut wooden floor planks; a second variation of the same floor; dark slate-blue carpet; a second variation of the same carpet.
Row 2: a plain slate-blue office wall section seen from the front; a second variation of the wall; the wall with a window showing a rainy night city with a few lit windows far away; a second window variation with rain streaks.
Row 3: a wall corner; a closed wooden door in the wall; a square wall pillar; a round wall clock on the wall.
Row 4: a wall-mounted lamp switched on; a wooden baseboard strip; a wall air vent; a framed abstract picture with no text.
```

## O03 라운지 — 4 × 4, 1024 × 1024

```
A sprite sheet of a small office lounge, 4 columns by 4 rows. Pixel grid: the whole sheet is 192 by 192 pixels (each cell 48 by 48 pixels), enlarged with sharp square pixels. Real sizes, as if all stood in one room next to a person 32 pixels tall (two thirds of a cell); the width of each item is given as a share of its cell's width:
Row 1: a two-seat fabric sofa seen from the front (almost the full width); a single armchair (1/2); a low wooden coffee table (5/8, low); a kitchen counter with an espresso machine on it (5/6).
Row 2: a plain kitchen counter section (5/6); a fridge (1/2 wide, almost the full cell tall); a rectangular rug (almost the full width, flat on the floor); a floor lamp switched on (1/4 wide, two thirds of the cell tall).
Row 3: a tall potted plant (1/2); a drinks vending machine with no text (1/2 wide, three quarters of the cell tall); a bean bag (1/2); a small side table (1/4).
Row 4: a wall-mounted TV switched off (2/3); a low shelf with books (5/8); an umbrella stand with a wet umbrella (1/5); a small pile of magazines with no readable text (1/4, low).
```

## I01 아이콘 — 4 × 4, 1024 × 1024

```
A sprite sheet of tiny pixel-art icons, 4 columns by 4 rows. Pixel grid: the whole sheet is 80 by 80 pixels (each cell 20 by 20 pixels, each icon at most 18 by 18), enlarged with sharp square pixels; lines are at least 2 pixels thick:
Row 1: a single sheet of paper; a small empty speech bubble; a thought cloud; an open book.
Row 2: a pencil; a play triangle; a green check mark; a red cross.
Row 3: an hourglass; an exclamation mark in a triangle; a coffee cup with steam; the letters zzz as a sleep symbol drawn as shapes.
Row 4: a star; a heart; a small check in a circle; leave this cell empty.
```

(아이콘 시트에서는 zzz만 글자 모양을 허용한다.)

## 캐릭터 공통

네 기본형은 생김새만 다르고 규칙은 같다.

```
Character rules: one young office worker, chibi proportions (head about a third of the body height), the same character with the same proportions in every cell, standing on the same baseline. Hair in flat dark grey (#5a5a5a with #3a3a3a shading), top clothes in flat light grey (#bababa with #9a9a9a shading and #dadada highlights), trousers dark slate (#2c3a45), shoes #0b0f13, natural skin tone (#f1c7a0 with #d39a6f shading). No other colours on the character. No chair, desk or props unless the row says so.
```

| 기본형 | 생김새 (프롬프트의 `<LOOK>`) |
|---|---|
| C1 | short neat hair, crew-neck sweater |
| C2 | long straight hair past the shoulders, open cardigan over a t-shirt |
| C3 | short spiky messy hair (straight, pointed tufts, not curly), hoodie with the hood down, headphones around the neck |
| C4 | round curly hair (tight soft curls), button shirt with rolled-up sleeves |

## C1~C4 걷기 — 4 × 4, 1024 × 1024

```
A character sprite sheet, 4 columns by 4 rows, of <LOOK>. Pixel grid: the whole sheet is 160 by 160 pixels (each cell 40 by 40 pixels), enlarged with sharp square pixels; the character is 32 pixels tall:
Row 1: walking towards the viewer, 4 frames of a walk cycle.
Row 2: walking away from the viewer (back view), 4 frames of a walk cycle.
Row 3: walking to the left (side view), 4 frames of a walk cycle.
Row 4: standing facing the viewer, 2 frames of a gentle idle breathing; standing seen from behind, 2 frames of idle breathing.
```

## C1~C4 동작 — 4 × 4, 1024 × 1024 (걷기 시트를 참고 이미지로 같이 넣기)

```
The same character as in the reference image: <LOOK>. Keep exactly the same face, hairstyle and hair shape, clothes, proportions and pixel scale as the reference; do not change the hair into another style. A sprite sheet, 4 columns by 4 rows. Pixel grid: the whole sheet is 160 by 160 pixels (each cell 40 by 40 pixels), enlarged with sharp square pixels; the character is 32 pixels tall when standing:
Row 1: sitting on an invisible seat seen from behind, typing on an invisible keyboard, 4 frames.
Row 2: sitting on an invisible seat facing the viewer, relaxed, 2 frames; sitting facing the viewer and dozing off with the head tilted, 2 frames.
Row 3: standing facing left and holding out a sheet of paper with one hand, 2 frames; standing facing left and reaching out to take something, 2 frames.
Row 4: facing the viewer cheering with both arms up, 2 frames; facing the viewer shaking the head no, 2 frames.
```
