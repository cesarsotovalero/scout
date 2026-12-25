import '@fontsource-variable/familjen-grotesk'
import './style.css'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { BrowserRouter, Link, NavLink, Route, Routes, useNavigate } from 'react-router'
import { AboutContext } from './about'
import { type About, useAnswer } from './api'
import { Backtest } from './Backtest'
import { CompanyView } from './Company'
import { Search } from './Search'
import { ThesisView } from './Thesis'

function App() {
  const about = useAnswer<About>('/about')
  const navigate = useNavigate()
  return (
    <>
      <header className="bar">
        <Link to="/" className="brand">
          <img src="/mark.svg" alt="" width="30" height="30" />
          Scout
        </Link>
        <nav>
          <NavLink to="/" end>
            Longlist
          </NavLink>
          <NavLink to="/backtest">Does it work?</NavLink>
        </nav>
        <form
          role="search"
          onSubmit={(event) => {
            event.preventDefault()
            const q = String(new FormData(event.currentTarget).get('q'))
            if (q.trim()) void navigate(`/companies?${new URLSearchParams({ q })}`)
          }}
        >
          <input type="search" name="q" aria-label="Find a company by name or number" placeholder="Find a company" />
        </form>
      </header>
      <main>
        {about.error && <p className="problem">Scout can't reach its server. {about.error}</p>}
        {about.data && (
          <AboutContext value={about.data}>
            <Routes>
              <Route path="/" element={<ThesisView />} />
              <Route path="/companies" element={<Search />} />
              <Route path="/companies/:id" element={<CompanyView />} />
              <Route path="/backtest" element={<Backtest />} />
              <Route
                path="*"
                element={
                  <p>
                    There is no page here. Go back to the <Link to="/">longlist</Link>.
                  </p>
                }
              />
            </Routes>
          </AboutContext>
        )}
      </main>
      <footer>
        <p>
          Contains data under the <a href="https://data.norge.no/nlod/no">Norwegian Licence for Open Government Data</a>,
          distributed by the <a href="https://www.brreg.no">Brønnøysund Register Centre</a>, and open data of{' '}
          <a href="https://bolagsverket.se">Bolagsverket</a> and <a href="https://www.scb.se">Statistics Sweden</a>. For research and education.
          Not investment advice.
        </p>
      </footer>
    </>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <BrowserRouter>
      <App />
    </BrowserRouter>
  </StrictMode>,
)
