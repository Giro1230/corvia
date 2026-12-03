import { useState } from 'react'
import ReactMarkdown from 'react-markdown'
import rehypeHighlight from 'rehype-highlight'
import remarkGfm from 'remark-gfm'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { t } from './texts'

const FOLD_LINES = 30

/** Agent output as markdown. Raw HTML is never rendered (react-markdown default),
 *  so output can't inject markup. Images are never loaded: a URL in agent output could
 *  carry data out (prompt injection), so they show as a link. Long output starts folded.
 *  Loaded lazily: markdown + highlighting is most of the bundle. */
export default function Markdown({ text }: { text: string }) {
  const lines = text.split('\n').length
  const long = lines > FOLD_LINES
  const [open, setOpen] = useState(!long)
  return (
    <div className="relative">
      <div
        className={cn(
          'md',
          !open &&
            'max-h-88 overflow-hidden [mask-image:linear-gradient(to_bottom,black_70%,transparent)]',
        )}
      >
        <ReactMarkdown
          remarkPlugins={[remarkGfm]}
          rehypePlugins={[[rehypeHighlight, { detect: true, ignoreMissing: true }]]}
          components={{
            img: ({ src, alt }) => (
              <a href={typeof src === 'string' ? src : undefined} target="_blank" rel="noreferrer noopener">
                [{t('image')}{alt ? `: ${alt}` : ''}]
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
      </div>
      {long && (
        <Button variant="outline" size="xs" className="mt-2" onClick={() => setOpen(!open)} aria-expanded={open}>
          {open ? t('fold') : t('unfold', { n: lines })}
        </Button>
      )}
    </div>
  )
}
