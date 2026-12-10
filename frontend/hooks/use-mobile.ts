import * as React from "react"

const DESKTOP_VIEWPORT = "(min-width: 64rem)"

export function useIsMobile() {
  const [isMobile, setIsMobile] = React.useState<boolean | undefined>(undefined)

  React.useEffect(() => {
    // Match the sidebar's Tailwind lg breakpoint, including fractional widths.
    const mql = window.matchMedia(DESKTOP_VIEWPORT)
    const onChange = () => setIsMobile(!mql.matches)
    mql.addEventListener("change", onChange)
    onChange()
    return () => mql.removeEventListener("change", onChange)
  }, [])

  return !!isMobile
}
