// One card per performer: transmitters, capsule, position, swaps, notes.
// Cards do not break across pages; the dashed frame is the cut line.
#import "common.typ": *
#show: page-setup

// The name, smaller if one of its words is wider than the card.
#let name-of(c, width) = {
  let size = th.size * 1.5
  let widest = calc.max(0pt, ..c.name.split(" ").map(w => measure(text(size: size, weight: "bold", w)).width))
  text(size: if widest > width { size * (width / widest) } else { size }, weight: "bold", c.name)
}

#let content-of(c, width) = [
  #grid(
    columns: (1fr, auto),
    name-of(c, width - measure(text(size: th.size * 1.2, weight: "bold")[#c.short]).width - 4pt),
    text(size: th.size * 1.2, fill: th.muted, weight: "bold")[#c.short],
  )
  #v(-2pt)
  #text(fill: th.muted)[#c.roles]
  #v(2pt)
  #if c.txs.len() > 0 {
    table(
      columns: (auto, auto, 1fr),
      table.header([TX], [Capsule], [Scenes]),
      ..c.txs.map(t => (mono(t.tx), [#t.capsule], [#t.scenes])).flatten(),
    )
  } else [_No transmitter in the plan._]
  #if c.position != "" [*Position:* #c.position \ ]
  #for s in c.swaps [→ #s \ ]
  #if c.notes != "" [#text(size: th.small)[#c.notes]]
]

// Every card has the same height, unless its texts need more.
#let card(c) = layout(size => {
  let inner = content-of(c, size.width - 18pt)
  let need = measure(block(width: size.width, inset: 9pt, inner)).height
  block(
    breakable: false,
    width: 100%,
    height: calc.max(data.card_height * 1cm, need),
    inset: 9pt,
    stroke: (paint: luma(140), thickness: 0.5pt, dash: "dashed"),
    inner,
  )
})

#grid(
  columns: (1fr,) * data.card_columns,
  column-gutter: 0pt,
  row-gutter: 0pt,
  ..data.cards.map(card),
)
