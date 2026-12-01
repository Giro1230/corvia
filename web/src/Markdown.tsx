import { useState } from 'react'
import ReactMarkdown from 'react-markdown'
import rehypeHighlight from 'rehype-highlight'
import remarkGfm from 'remark-gfm'

const FOLD_LINES = 30

/** Agent output as markdown. Raw HTML is never rendered (react-markdown default),
 *  so output can't inject markup. Images are never loaded: a URL in agent output could
 *  carry data out (prompt injection), so they show as a link. Long output starts folded. */
export default function Markdown({ text }: { text: string }) {
  const long = text.split('\n').length > FOLD_LINES
  const [open, setOpen] = useState(!long)
  return (
    <div className={`md ${open ? '' : 'folded'}`}>
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[[rehypeHighlight, { detect: true, ignoreMissing: true }]]}
        components={{
          img: ({ src, alt }) => (
            <a href={typeof src === 'string' ? src : undefined} target="_blank" rel="noreferrer noopener">
              [이미지{alt ? `: ${alt}` : ''}]
            </a>
          ),
          a: ({ href, children }) => (
            <a href={href} target="_blank" rel="noreferrer noopener">
              {children}
            </a>
          ),
        }}
      >
        {text}
      </ReactMarkdown>
      {long && (
        <button type="button" className="ghost small fold" onClick={() => setOpen(!open)} aria-expanded={open}>
          {open ? '접기' : `펼치기 (${text.split('\n').length}줄)`}
        </button>
      )}
    </div>
  )
}
