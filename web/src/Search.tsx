import { useSearchParams } from 'react-router'
import { type Row, useAnswer } from './api'
import { Rows } from './Rows'

export function Search() {
  const [params] = useSearchParams()
  const q = params.get('q') ?? ''
  const { data, error } = useAnswer<Row[]>(`/companies?${new URLSearchParams({ q })}`)
  return (
    <>
      <title>{`${q}, Scout`}</title>
      <h1>Companies named “{q}”</h1>
      {error && <p className="problem">{error}</p>}
      {data?.length === 0 && (
        <p>No company has this name or number. Scout knows Norwegian limited companies with 20 or more employees.</p>
      )}
      {data && data.length > 0 && <Rows rows={data} />}
    </>
  )
}
