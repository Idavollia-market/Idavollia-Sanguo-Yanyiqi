/**
 * 三国军情面板。按当前投影显示兵力、外交与棋谱，仅向获准席位提供议和操作。
 */
'use strict'

const drawActions = new Set(['offer_draw', 'accept_draw', 'decline_draw'])

function renderCouncil() {
  const state = panel.view.public_state
  const seatNames = new Map(panel.view.players.map(seat => [seat.actor_id, seat.display_name]))
  const rows = state.countries.map(c => {
    const row = document.createElement('div'), sigil = document.createElement('span')
    const who = document.createElement('span'), status = document.createElement('small')
    row.className = c.live ? 'country' : 'country out'
    sigil.className = 'sigil disc'
    sprite(sigil, c.camp + '_king')
    who.className = 'who'
    who.textContent = names[c.camp] + ' · ' + (seatNames.get(c.actor) || c.name)
    status.textContent = !c.live ? '出局' : c.checked ? '被将' : c.strength + ' 子'
    row.append(sigil, who, status)
    return row
  })
  $('countries').replaceChildren(...rows)
  const patron = state.pieces.find(p => p.home === 'han' && p.kind !== 'emperor')
  $('treaty').textContent = !state.treaty_used ? '汉军未动。魏点 Q10，吴点 P9，蜀点 Q8，汉帝 Q9。' :
    (state.alliance ? state.alliance.map(c => names[c]).join('、') + '结盟。' : '现无盟约。') +
    (patron ? '汉军归' + names[patron.owner] + '。' : '汉军已离盘。')
  $('summary').textContent = state.summary
  const controls = panel.readOnly ? [] : panel.view.allowed_actions.filter(a => drawActions.has(a.action_type)).map(a => {
    const button = document.createElement('button')
    button.type = 'button'
    button.textContent = a.label
    button.addEventListener('click', () => panel.submit(a.action_type, {}))
    return button
  })
  $('actions').replaceChildren(...controls)
  renderStatus()
}

function renderStatus() {
  for (const button of $('actions').children) button.disabled = panel.busy
  $('feedback').textContent = panel.error || (panel.busy ? '已提交，等待表态结果。' : '')
}

const panel = connectPanel('council', renderCouncil, renderStatus)
