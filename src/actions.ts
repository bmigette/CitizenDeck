import { createContext, useContext, useEffect, useRef, useState } from 'react'
import { triggerAction } from './api'
import { useStore } from './store'

/** Provided by Dashboard panels so interactive widgets stay inert while dragging/editing. */
export const EditingContext = createContext(false)
export const useEditing = () => useContext(EditingContext)

export function useActionsAllowed() {
  return useStore((s) => Boolean(s.state?.game.user_cfg.actions_enabled || s.state?.status.mode === 'demo'))
}

/**
 * Shared click + touch action trigger with cross-device visual feedback and tactile press state.
 * Fires on click (safe during touch scrolling; zero delay with `touch-action: manipulation`).
 */
export function useActionTrigger(
  action: string | undefined,
  opts?: { hold?: number; editing?: boolean; matchActions?: string[] },
) {
  const ctxEditing = useEditing()
  const editing = opts?.editing ?? ctxEditing
  const actionsAllowed = useActionsAllowed()
  const [feedback, setFeedback] = useState<'ok' | 'err' | null>(null)
  const [pressed, setPressed] = useState(false)
  const timerRef = useRef<number | undefined>(undefined)
  const matchKey = opts?.matchActions ? opts.matchActions.join('|') : (action ?? '')

  const flash = (kind: 'ok' | 'err') => {
    setFeedback(kind)
    window.clearTimeout(timerRef.current)
    timerRef.current = window.setTimeout(() => setFeedback(null), 650)
  }

  useEffect(() => {
    if (!matchKey) return
    const matches = new Set(matchKey.split('|'))
    let seenSeq = useStore.getState().lastAction?.seq ?? 0
    const unsub = useStore.subscribe((state) => {
      const pulse = state.lastAction
      if (!pulse || pulse.seq <= seenSeq) return
      seenSeq = pulse.seq
      if (matches.has(pulse.name)) {
        flash(pulse.status === 'ok' ? 'ok' : 'err')
      }
    })
    return () => {
      unsub()
      window.clearTimeout(timerRef.current)
    }
  }, [matchKey])

  const trigger = async () => {
    if (editing || !action || !actionsAllowed) return
    try {
      const r = await triggerAction(action, opts?.hold)
      flash(r.status === 'ok' ? 'ok' : 'err')
    } catch {
      flash('err')
    }
  }

  const pointerProps = {
    onPointerDown: () => {
      if (!editing && actionsAllowed) setPressed(true)
    },
    onPointerUp: () => setPressed(false),
    onPointerCancel: () => setPressed(false),
    onPointerLeave: () => setPressed(false),
  }

  return { editing, actionsAllowed, feedback, pressed, trigger, pointerProps }
}
