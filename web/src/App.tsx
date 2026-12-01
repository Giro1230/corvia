import { useEffect, useState, type FormEvent } from 'react'
import { api, ApiError, type Me } from './api'

type View = { kind: 'loading' } | { kind: 'setup' } | { kind: 'login' } | { kind: 'home'; me: Me }

export default function App() {
  const [view, setView] = useState<View>({ kind: 'loading' })

  async function refresh() {
    try {
      setView({ kind: 'home', me: await api<Me>('GET', '/me') })
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 401)) throw e
      const { needs_setup } = await api<{ needs_setup: boolean }>('GET', '/setup')
      setView({ kind: needs_setup ? 'setup' : 'login' })
    }
  }

  useEffect(() => {
    refresh()
  }, [])

  switch (view.kind) {
    case 'loading':
      return null
    case 'setup':
      return <Setup onDone={refresh} />
    case 'login':
      return <Login onDone={refresh} />
    case 'home':
      return <Home me={view.me} onLogout={() => api('POST', '/logout').then(refresh)} />
  }
}

function useSubmit(send: (form: FormData) => Promise<unknown>, onDone: () => void) {
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  async function onSubmit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()
    setBusy(true)
    setError('')
    try {
      await send(new FormData(e.currentTarget))
      onDone()
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }
  return { onSubmit, error, busy }
}

function Field({ label, ...input }: { label: string } & React.InputHTMLAttributes<HTMLInputElement>) {
  return (
    <label>
      {label}
      <input required {...input} />
    </label>
  )
}

function Setup({ onDone }: { onDone: () => void }) {
  const urlToken = new URLSearchParams(location.search).get('setup') ?? ''
  const { onSubmit, error, busy } = useSubmit(async (f) => {
    await api('POST', '/setup', Object.fromEntries(f))
    history.replaceState(null, '', '/') // drop the token from the address bar
  }, onDone)
  return (
    <form className="card" onSubmit={onSubmit}>
      <h1>Crew 시작하기</h1>
      <p className="muted">관리자 계정과 첫 워크스페이스를 만듭니다.</p>
      <Field label="이름" name="name" autoComplete="name" />
      <Field label="이메일" name="email" type="email" autoComplete="email" />
      <Field label="비밀번호 (8자 이상)" name="password" type="password" minLength={8} autoComplete="new-password" />
      <Field label="워크스페이스 이름" name="workspace" defaultValue="My Crew" />
      {urlToken ? (
        <input type="hidden" name="token" value={urlToken} />
      ) : (
        <Field label="설정 토큰 (서버 로그의 first-run setup 줄)" name="token" autoComplete="off" />
      )}
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={busy}>만들기</button>
    </form>
  )
}

function Login({ onDone }: { onDone: () => void }) {
  const { onSubmit, error, busy } = useSubmit(
    (f) => api('POST', '/login', Object.fromEntries(f)),
    onDone,
  )
  return (
    <form className="card" onSubmit={onSubmit}>
      <h1>로그인</h1>
      <Field label="이메일" name="email" type="email" autoComplete="email" />
      <Field label="비밀번호" name="password" type="password" autoComplete="current-password" />
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={busy}>로그인</button>
    </form>
  )
}

function Home({ me, onLogout }: { me: Me; onLogout: () => void }) {
  const ws = me.workspaces[0]
  return (
    <main className="home">
      <header>
        <strong>Crew</strong>
        <span className="muted">{ws?.name}</span>
        <span className="spacer" />
        <span className="muted">{me.name}</span>
        <button className="ghost" onClick={onLogout}>로그아웃</button>
      </header>
      <section className="empty">
        <h2>아직 작업이 없습니다</h2>
        <p className="muted">러너를 연결하면 여기서 팀에게 일을 맡길 수 있습니다.</p>
      </section>
    </main>
  )
}
