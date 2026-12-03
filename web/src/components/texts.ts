import { texts } from '@/lib/i18n'

export const t = texts(
  { image: '이미지', fold: '접기', unfold: '펼치기 ({n}줄)', cancel: '취소', resize: '너비 조절 (←→, 두 번 클릭하면 처음대로)' },
  { image: 'image', fold: 'Show less', unfold: (v) => `Show more (${v.n} ${v.n === 1 ? 'line' : 'lines'})`, cancel: 'Cancel', resize: 'Resize (← →, double-click to reset)' },
  { image: '画像', fold: '折りたたむ', unfold: 'もっと見る（{n}行）', cancel: 'キャンセル', resize: '幅を調整（← →、ダブルクリックで元に戻す）' },
)
