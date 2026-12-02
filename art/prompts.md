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

캐릭터는 **걷기 시트를 먼저** 만든다. 동작 시트를 만들 때 걷기 시트를 참고 이미지로 같이 넣고 (프롬프트에도 같은 생김새 문구가 들어간다. 그림만 주면 머리 모양이 다른 기본형 쪽으로 바뀌곤 한다), 동작 시트는 걷기 시트의 크기 비율을 그대로 쓴다 (slice.py가 알아서 맞춘다).

## 공통 문구

모든 프롬프트 끝에 붙인다.

```
Style: 16-bit pixel art, 3/4 top-down view (camera about 45 degrees above), crisp square pixels with no anti-aliasing and no blur, 1-pixel dark outline (#0b0f13), light from the upper left, limited palette. Mood: an office at night on a rainy evening, dark slate-blue shadows (#141b22, #1f2a33, #2c3a45), walnut wood (#5a3b27, #7a5236, #9c6b45), warm amber desk-lamp light (#f2c66d, #f8dc9a), cream paper (#efe7d8), plant green (#2f5e47, #4f8f6a).
Layout: a sprite sheet on a flat solid magenta background (#FF00FF) everywhere, no gradient, no shadow on the background, no floor under the objects. Equal-size cells in an exact grid, one item centred in each cell with clear magenta space around it, nothing crossing into a neighbouring cell, no grid lines, no borders, no labels, no text, no numbers, no logos, no watermark. Every item at the same pixel scale.
```

## O01 가구 — 5 × 4, 1536 × 1024

```
A sprite sheet of office furniture, 5 columns by 4 rows, in this order, left to right, top to bottom:
Row 1: a wooden office desk seen from the front-left, empty top; an office chair seen from behind; the same office chair seen from the front; a computer monitor seen from the front with a plain flat dark screen (#203040), nothing on the screen; a keyboard.
Row 2: an open laptop seen from behind; a small desk lamp switched off; the same desk lamp switched on with a warm glow on its shade; a coffee mug; a small stack of papers.
Row 3: a small round meeting table; an office chair seen from the side; a tall wooden bookcase with books; a large potted plant; a small potted succulent.
Row 4: a small waste bin; a whiteboard on legs with blank board; an office printer; a short filing cabinet; a water cooler.
```

## O02 벽 · 바닥 — 4 × 4, 1024 × 1024

```
A sprite sheet of square tiles for a top-down office, 4 columns by 4 rows, each tile filling its whole cell edge to edge so it repeats seamlessly. Very low resolution: each tile is only 32 by 32 big square pixels, so every pixel is clearly visible as a large block and planks are at most 4 pixels thick. No soft glow, no gradients, no light spilling onto the wall:
Row 1: dark walnut wooden floor planks; a second variation of the same floor; dark slate-blue carpet; a second variation of the same carpet.
Row 2: a plain slate-blue office wall section seen from the front; a second variation of the wall; the wall with a window showing a rainy night city with a few lit windows far away; a second window variation with rain streaks.
Row 3: a wall corner; a closed wooden door in the wall; a square wall pillar; a round wall clock on the wall.
Row 4: a wall-mounted lamp switched on; a wooden baseboard strip; a wall air vent; a framed abstract picture with no text.
```

## O03 라운지 — 4 × 4, 1024 × 1024

```
A sprite sheet of a small office lounge, 4 columns by 4 rows:
Row 1: a two-seat fabric sofa seen from the front; a single armchair; a low wooden coffee table; a kitchen counter with an espresso machine on it.
Row 2: a plain kitchen counter section; a fridge; a rectangular rug; a floor lamp switched on.
Row 3: a tall potted plant; a drinks vending machine with no text; a bean bag; a small side table.
Row 4: a wall-mounted TV switched off; a low shelf with books; an umbrella stand with a wet umbrella; a small pile of magazines with no readable text.
```

## I01 아이콘 — 4 × 4, 1024 × 1024

```
A sprite sheet of tiny pixel-art icons (each about 12 by 12 pixels of art), 4 columns by 4 rows:
Row 1: a single sheet of paper; a speech bubble tail pointing down; a thought cloud; an open book.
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
A character sprite sheet, 4 columns by 4 rows, of <LOOK>:
Row 1: walking towards the viewer, 4 frames of a walk cycle.
Row 2: walking away from the viewer (back view), 4 frames of a walk cycle.
Row 3: walking to the left (side view), 4 frames of a walk cycle.
Row 4: standing facing the viewer, 2 frames of a gentle idle breathing; standing seen from behind, 2 frames of idle breathing.
```

## C1~C4 동작 — 4 × 4, 1024 × 1024 (걷기 시트를 참고 이미지로 같이 넣기)

```
The same character as in the reference image: <LOOK>. Keep exactly the same face, hairstyle and hair shape, clothes, proportions and pixel scale as the reference; do not change the hair into another style. A sprite sheet, 4 columns by 4 rows:
Row 1: sitting on an invisible seat seen from behind, typing on an invisible keyboard, 4 frames.
Row 2: sitting on an invisible seat facing the viewer, relaxed, 2 frames; sitting facing the viewer and dozing off with the head tilted, 2 frames.
Row 3: standing facing left and holding out a sheet of paper with one hand, 2 frames; standing facing left and reaching out to take something, 2 frames.
Row 4: facing the viewer cheering with both arms up, 2 frames; facing the viewer shaking the head no, 2 frames.
```
