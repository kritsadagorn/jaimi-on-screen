# มาสคอต Jaimi

หัวไชเท้าสีชมพูพาสเทล ตัวเตี้ยกลม มีใบอ่อนสองใบบนหัว วาดแบบ flat ไม่มีเส้นขอบดำ ไม่มีไล่สี ไม่มีแสงเรือง
ใบอ่อนทำหน้าที่เหมือนเสาอากาศ: แกว่งตอนว่าง ตั้งขึ้นตอนฟัง และตกลงตอนหลับ

<p>
<img src="preview/jaimi-idle.gif" width="128" alt="idle">
<img src="preview/jaimi-listen.gif" width="128" alt="listen">
<img src="preview/jaimi-think.gif" width="128" alt="think">
<img src="preview/jaimi-talk.gif" width="128" alt="talk">
<img src="preview/jaimi-sleep.gif" width="128" alt="sleep">
<img src="preview/jaimi-happy.gif" width="128" alt="happy">
</p>

<img src="preview/themes.png" alt="ธีมสี pink mint sky lemon lilac stone">

## ไฟล์

| path | คืออะไร | ขนาด |
|---|---|---|
| `src/_jaimi.js` | ตัวมาสคอต (ตัว, ใบ, หน้า, เงา) ใช้ร่วมกันทุกท่า | |
| `src/jaimi-<state>.js` | 6 ท่า: idle, listen, think, talk, sleep, happy | |
| `out/jaimi.png` | atlas ที่แอปใช้จริง เก็บเฉพาะเฟรมที่ไม่ซ้ำกัน (89 จาก 165 เฟรม) ช่องละ 32×32 | ~9 KB |
| `out/jaimi.json` | ลำดับเฟรมของแต่ละท่า, fps, จุดหมุน, สีที่ใช้เปลี่ยนธีม, ธีมสำเร็จรูป | ~3 KB |
| `icon/` | ไอคอน 16 px วาดมือสำหรับ tray, 32 ถึง 256 สำหรับแอป และ `jaimi.ico` (16/32/48/256) | |
| `preview/` | GIF ไว้ดูตัวอย่าง (แอปไม่ได้ใช้) | |

## การเปลี่ยนสี

ตัวมาสคอตใช้สีตัว 4 สี (ขอบ, แก้ม, เนื้อ, ไฮไลต์) และสีใบ 2 สี (ก้าน, ใบ) ตามที่ระบุใน `recolor` ของ `out/jaimi.json`
แอปจะแทนสีเหล่านี้ด้วยสีของธีม ลำดับต้องตรงกัน แทนแบบตรงตัวทีละ pixel จึงเพิ่มสีได้ไม่จำกัดโดยไม่ต้องมีไฟล์รูปเพิ่ม
สีหน้า (`#51434a`) กับเงาโปร่งแสงใต้ตัวไม่เปลี่ยน

## สร้างใหม่

วาดด้วย [pixelfx](https://github.com/patch-gg/pixelfx) (MIT) ใช้เป็นเครื่องมือตอนพัฒนาเท่านั้น ไม่ได้แนบไปกับแอป

```bash
git clone https://github.com/patch-gg/pixelfx tools/pixelfx   # ครั้งแรกครั้งเดียว (อยู่ใน .gitignore)
node assets/mascot/build.mjs            # out/ + icon/ + preview/
node assets/mascot/build.mjs --review   # + preview/review.png ทุกท่าในภาพเดียว
```

ต้องใช้ Node 18 ขึ้นไป และต้องมี ffmpeg ถ้าจะทำ GIF
