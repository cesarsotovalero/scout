import { createContext, useContext } from 'react'
import type { About } from './api'

export const AboutContext = createContext<About | null>(null)

/** Measures, sectors and counties. The pages are only shown once they are there. */
export function useAbout(): About {
  return useContext(AboutContext)!
}
