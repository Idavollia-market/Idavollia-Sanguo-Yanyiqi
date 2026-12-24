/** 三国兵力。按宿主下发的公开投影重绘，不保留上一个席位的数据。 */
'use strict'
const rows = document.getElementById('rows')
const note = document.getElementById('note')
function add(host,tag,text) {
  const node = document.createElement(tag)
  if (text != null) node.textContent = text
  host.append(node)
  return node
}
function entry(title, value, caption, active, color) {
  const row = add(rows,'section')
  if (color) row.style.setProperty('--dot',color)
  row.classList.toggle('active',!!active)
  add(row,'b',title)
  add(row,'strong',value)
  if (caption) add(row,'p',caption)
  return row
}
function render(view) {
  const state = view.public_state
  if (note) {
    note.replaceChildren()
    const record = state.record || []
    if (!record.length) add(note, 'p', state.summary)
    record.slice().reverse().forEach((text, i) => add(note, 'p', '第 ' + (state.ply - i) + ' 手 · ' + text))
    return
  }
  rows.replaceChildren()
  const nations={wu:'吴',wei:'魏',shu:'蜀'}
  const colors={wu:'#68d89e',wei:'#d0dce6',shu:'#ff856d'}
  for (const c of state.countries) {
    entry(nations[c.camp]+'国 · '+c.name,c.live?'在场 '+c.strength+' 子':'已出局',
      c.checked?'被将军 · 来自 '+c.attackers.join('、'):'',c.live && state.turn===c.camp,colors[c.camp])
  }
}
window.addEventListener('message',({source,data})=>{
  if (source===parent && data?.type==='view_sync' && data.view?.public_state) render(data.view)
})
const main = document.querySelector('main')
new ResizeObserver(()=>parent.postMessage({type:'resize',height:Math.ceil(main.getBoundingClientRect().height + document.body.getBoundingClientRect().top)},'*')).observe(main)
parent.postMessage({type:'ready'},'*')
