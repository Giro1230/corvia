import { Languages } from 'lucide-react'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { lang, LANGS, setLang, type Lang } from '@/lib/i18n'
import { cn } from '@/lib/utils'

/** Picks the app's language; each name is written in its own language. */
export function LangSelect({ className }: { className?: string }) {
  return (
    <Select value={lang()} onValueChange={(l) => setLang(l as Lang)}>
      <SelectTrigger size="sm" aria-label="Language / 언어 / 言語" className={cn('h-8 w-auto gap-1.5 border-0 px-2 text-xs text-muted-foreground shadow-none', className)}>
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
