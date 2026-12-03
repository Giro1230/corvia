import { QueryClientProvider } from '@tanstack/react-query'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router/dom'
import { Toaster } from '@/components/ui/sonner'
import { TooltipProvider } from '@/components/ui/tooltip'
import { router } from './app/router'
import { useLang } from './lib/i18n'
import { keyOf, queryClient } from './lib/query'
import './styles.css'

// Who is signed in, asked while the first screen's code still loads (one round trip saved).
void queryClient.prefetchQuery({ queryKey: keyOf('/me'), retry: false })

/** A new language re-mounts the screens, so every text is read again (lib/i18n.ts). */
function App() {
  const lang = useLang()
  return (
    <TooltipProvider key={lang} delayDuration={300}>
      <RouterProvider router={router} />
      <Toaster position="bottom-right" />
    </TooltipProvider>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <App />
    </QueryClientProvider>
  </StrictMode>,
)
