import { Check, Copy } from 'lucide-react'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { t } from './texts'

/** A shell command with a copy button. */
export function Command({ text, label = t('copyCommand') }: { text: string; label?: string }) {
  const [copied, setCopied] = useState(false)
  const copy = async () => {
    await navigator.clipboard.writeText(text)
    setCopied(true)
    setTimeout(() => setCopied(false), 1500)
  }
  return (
    <div className="relative">
      <pre className="overflow-x-auto rounded-lg border bg-ink p-3 pr-12 font-mono text-[0.8rem] leading-relaxed">{text}</pre>
      <Button variant="ghost" size="icon-sm" className="absolute top-1.5 right-1.5" onClick={copy} aria-label={label}>
        {copied ? <Check className="text-mint" /> : <Copy />}
      </Button>
    </div>
  )
}
