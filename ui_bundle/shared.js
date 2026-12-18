/**
 * 三国演弈棋面板的宿主通信与棋面图集。先注册消息监听再握手，统一处理动作回执与高度同步。
 */
'use strict'

const $ = id => document.getElementById(id)
const camps = ['wu', 'wei', 'shu', 'han']
const names = { wu: '吴', wei: '魏', shu: '蜀', han: '汉' }
const kinds = ['king', 'rook', 'horse', 'cannon', 'elephant', 'guard', 'pawn', 'emperor']

function sprite(node, asset) {
  const [camp, kind] = asset.split('_')
  node.style.backgroundPosition = (100 * kinds.indexOf(kind) / 7) + '% ' + (100 * camps.indexOf(camp) / 3) + '%'
}

function connectPanel(panelId, onView, onStatus) {
  let pending, submittedSeq, requestNo = 0, lastHeight = 0
  const requestPrefix = panelId + '-' + performance.timeOrigin + '-'
  const session = {
    view: undefined,
    readOnly: true,
    error: '',
    allows(type) {
      return !this.readOnly && this.view?.allowed_actions.some(a => a.action_type === type)
    },
    get busy() {
      return !!pending || (submittedSeq !== undefined && submittedSeq === this.view?.phase_seq)
    },
    submit(type, payload) {
      if (this.busy || !this.allows(type)) return
      pending = { id: requestPrefix + (++requestNo), seq: this.view.phase_seq }
      this.error = ''
      parent.postMessage({
        type: 'action_submit',
        request_id: pending.id,
        action_type: type,
        payload,
        expected_phase_seq: pending.seq
      }, '*')
      onStatus()
    },
    resize
  }

  function resize() {
    const height = Math.ceil($('stage').getBoundingClientRect().height)
    if (!Number.isFinite(height) || height <= 0 || height === lastHeight) return
    lastHeight = height
    parent.postMessage({ type: 'resize', height }, '*')
  }

  window.addEventListener('message', ({ source, data }) => {
    if (source !== parent || !data) return
    if (data.type === 'view_sync' && Array.isArray(data.view?.public_state?.pieces)) {
      const prev = session.view, next = data.view
      const rewind = prev && (next.phase_seq < prev.phase_seq || next.public_state.ply < prev.public_state.ply)
      const reset = prev?.room_id !== next.room_id || prev?.viewer_id !== next.viewer_id ||
        session.readOnly !== (data.read_only === true) || rewind
      const changed = reset || prev?.phase_seq !== next.phase_seq || prev?.phase !== next.phase ||
        prev?.active_speaker_id !== next.active_speaker_id || prev?.public_state.ply !== next.public_state.ply
      if (changed) {
        pending = undefined
        submittedSeq = undefined
        session.error = ''
      }
      session.view = next
      session.readOnly = data.read_only === true
      onView(data, changed, reset)
      resize()
    } else if (data.type === 'action_result' && pending && data.request_id === pending.id) {
      if (data.ok) submittedSeq = pending.seq
      else session.error = data.error || '操作未获接受，请重新选择。'
      pending = undefined
      onStatus()
      resize()
    }
  })

  new ResizeObserver(resize).observe($('stage'))
  parent.postMessage({ type: 'ready' }, '*')
  resize()
  return session
}
