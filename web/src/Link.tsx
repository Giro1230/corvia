import { type AnchorHTMLAttributes } from 'react'
import { navigate } from './hooks'

export function Link({ to, ...props }: { to: string } & AnchorHTMLAttributes<HTMLAnchorElement>) {
  return (
    <a
      href={to}
      onClick={(e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return // let the browser open a new tab
        e.preventDefault()
        navigate(to)
      }}
      {...props}
    />
  )
}
