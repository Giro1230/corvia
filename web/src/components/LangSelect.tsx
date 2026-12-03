import { Languages } from 'lucide-react'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { api } from '@/lib/api'
import { lang, LANGS, setLang, type Lang } from '@/lib/i18n'
import { keyOf, queryClient } from '@/lib/query'
import type { Me } from '@/lib/types'
import { cn } from '@/lib/utils'

/** Switches the app's language and, when signed in, saves it to the account for every device. */
function pickLang(l: Lang) {
  // the cached account first: the app re-mounts on the change and must not switch back
  queryClient.setQueryData<Me>(keyOf('/me'), (me) => me && { ...me, lang: l })
  setLang(l)
  api('PATCH', '/me', { lang: l }).catch(() => {}) // signed out: this browser only
}

/** Picks the app's language; each name is written in its own language. */
export function LangSelect({ className, plain }: { className?: string; plain?: boolean }) {
  return (
    <Select value={lang()} onValueChange={(l) => pickLang(l as Lang)}>
      <SelectTrigger
        size="sm"
        aria-label="Language / 언어 / 言語"
        className={cn(!plain && 'h-8 w-auto gap-1.5 border-0 px-2 text-xs text-muted-foreground shadow-none', className)}
      >
        <Languages className="size-3.5" aria-hidden />
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {Object.entries(LANGS).map(([k, name]) => (
          <SelectItem key={k} value={k} lang={k}>
            {name}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}
