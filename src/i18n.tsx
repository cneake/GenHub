import { createContext, useContext, useState, useCallback, useEffect } from 'react'

type Locale = 'zh' | 'en'

import zhData from './locales/zh.json'
import enData from './locales/en.json'

const locales: Record<string, any> = { zh: zhData, en: enData }
const STORAGE_KEY = 'genhub_locale'

interface I18nContextType {
  t: (key: string, fallback?: string) => string
  locale: Locale
  setLocale: (locale: Locale) => void
  switchLocale: () => void
}

const I18nContext = createContext<I18nContextType>({
  t: (key: string) => key,
  locale: 'zh',
  setLocale: () => {},
  switchLocale: () => {},
})

export function I18nProvider({ children }: { children: React.ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>(() => {
    // 从 localStorage 恢复语言偏好
    try {
      const saved = localStorage.getItem(STORAGE_KEY)
      if (saved === 'zh' || saved === 'en') return saved
    } catch {}
    return 'zh'
  })

  // 持久化语言选择
  useEffect(() => {
    try { localStorage.setItem(STORAGE_KEY, locale) } catch {}
  }, [locale])

  const t = useCallback((key: string, fallback?: string) => {
    const localeData = locales[locale] || {}
    return localeData[key] || fallback || key
  }, [locale])

  const setLocale = useCallback((l: Locale) => {
    setLocaleState(l)
  }, [])

  const switchLocale = useCallback(() => {
    setLocaleState(prev => prev === 'zh' ? 'en' : 'zh')
  }, [])

  return (
    <I18nContext.Provider value={{ t, locale, setLocale, switchLocale }}>
      {children}
    </I18nContext.Provider>
  )
}

export function useI18n() {
  return useContext(I18nContext)
}
