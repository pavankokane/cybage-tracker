import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'

function normalizeToDdmmyyyy(dateStr) {
  if (!dateStr) return ''
  const clean = String(dateStr).replace(/[\s/]/g, '-').trim()
  const parts = clean.split('-')
  if (parts.length < 3) return clean
  if (isNaN(parts[1])) {
    const cap = parts[1].charAt(0).toUpperCase() + parts[1].slice(1).toLowerCase()
    return `${parts[0].padStart(2, '0')}-${cap}-${parts[2]}`
  }
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
  const idx = parseInt(parts[1], 10) - 1
  if (idx >= 0 && idx < 12) return `${parts[0].padStart(2, '0')}-${months[idx]}-${parts[2]}`
  return clean
}

function parseHoursToFloat(timeStr) {
  if (!timeStr || ['N/A', ''].includes(timeStr)) return 0.0
  try {
    const cleanStr = String(timeStr).trim()
    const parts = cleanStr.includes(':') ? cleanStr.split(':') : [cleanStr, '0']
    const hours = parseInt(parts[0], 10) || 0
    const minutes = parseInt(parts[1], 10) || 0
    return hours + minutes / 60.0
  } catch {
    return 0.0
  }
}

function formatHhmm(val) {
  let h = Math.floor(val)
  let m = Math.round((val - h) * 60)
  if (m === 60) {
    h += 1
    m = 0
  }
  return `${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}`
}

function parseCustomDateTime(dateStr, timeStr) {
  try {
    const dateParts = dateStr.split('-')
    const timeParts = timeStr.split(' ')[0].split(':')
    const isPm = timeStr.toLowerCase().includes('pm')
    const isAm = timeStr.toLowerCase().includes('am')
    let hours = parseInt(timeParts[0], 10)
    const minutes = parseInt(timeParts[1], 10) || 0
    const seconds = parseInt(timeParts[2], 10) || 0
    if (isPm && hours < 12) hours += 12
    if (isAm && hours === 12) hours = 0
    const months = { Jan: 0, Feb: 1, Mar: 2, Apr: 3, May: 4, Jun: 5, Jul: 6, Aug: 7, Sep: 8, Oct: 9, Nov: 10, Dec: 11 }
    const month = isNaN(dateParts[1]) ? months[dateParts[1]] : parseInt(dateParts[1], 10) - 1
    return new Date(parseInt(dateParts[2], 10), month, parseInt(dateParts[0], 10), hours, minutes, seconds)
  } catch {
    return new Date()
  }
}

function getMondayKey(d) {
  const copy = new Date(d.getFullYear(), d.getMonth(), d.getDate())
  const day = copy.getDay()
  const diff = day === 0 ? 6 : day - 1
  copy.setDate(copy.getDate() - diff)
  return `${copy.getFullYear()}-${copy.getMonth()}-${copy.getDate()}`
}

function computeWidgetMetrics(attendanceData, timetableData) {
  const now = new Date()
  const currentMonth = now.toLocaleString('default', { month: 'short' })
  const currentYear = now.getFullYear().toString()
  const todayStr = `${now.getDate().toString().padStart(2, '0')}-${currentMonth}-${currentYear}`
  const thisWeekKey = getMondayKey(now)
  const months = { Jan: 0, Feb: 1, Mar: 2, Apr: 3, May: 4, Jun: 5, Jul: 6, Aug: 7, Sep: 8, Oct: 9, Nov: 10, Dec: 11 }

  const daysGroup = {}
  ;(timetableData || []).forEach((log) => {
    if (!log || !log['Machine Name'] || !log['Date'] || !log['Time']) return
    const normalized = normalizeToDdmmyyyy(log.Date)
    if (!daysGroup[normalized]) daysGroup[normalized] = []
    daysGroup[normalized].push({ ...log, Date: normalized })
  })

  const swipeTotalsByDateStr = {}
  let isCurrentlyInToday = false
  let todayLiveSeconds = 0

  Object.keys(daysGroup).forEach((dStr) => {
    const sortedLogs = daysGroup[dStr].sort(
      (a, b) => parseCustomDateTime(a.Date, a.Time) - parseCustomDateTime(b.Date, b.Time)
    )
    let totalSeconds = 0
    let currentInTime = null

    sortedLogs.forEach((log) => {
      const machine = String(log['Machine Name']).toLowerCase()
      if ((machine.includes('tripod') || machine.includes('barrier') || machine.includes('basement')) && !machine.includes('main gate')) {
        const logTime = parseCustomDateTime(log.Date, log.Time)
        const direction = String(log.Direction).trim().toLowerCase()
        if (direction === 'entry') {
          currentInTime = logTime
        } else if (direction === 'exit' && currentInTime) {
          totalSeconds += (logTime - currentInTime) / 1000
          currentInTime = null
        }
      }
    })

    if (currentInTime && dStr === todayStr) {
      isCurrentlyInToday = true
      const diff = (now - currentInTime) / 1000
      if (diff > 0) totalSeconds += diff
    }

    if (dStr === todayStr) {
      todayLiveSeconds = totalSeconds
    }
    swipeTotalsByDateStr[dStr] = totalSeconds / 3600
  })

  let weekTotalHours = 0
  const processedDates = new Set()

  ;(attendanceData || []).forEach((row) => {
    if (!row) return
    const dateStr = row['Date']
    const hoursStr = row['Actual Working Hours - Swipes (A)'] || '00:00'
    const status = String(row['Status'] || '').toLowerCase()
    if (!dateStr || dateStr === 'N/A') return

    const dateParts = dateStr.split('-')
    if (dateParts.length < 3) return
    processedDates.add(dateStr)

    let dailyOffice = parseHoursToFloat(hoursStr)
    if (swipeTotalsByDateStr[dateStr] > 0 && (dateStr === todayStr || dailyOffice === 0)) {
      dailyOffice = swipeTotalsByDateStr[dateStr]
    }
    if (status.includes('holiday') || status.includes('leave')) {
      dailyOffice += 8.0
    }

    const rowDate = new Date(parseInt(dateParts[2], 10), months[dateParts[1]], parseInt(dateParts[0], 10))
    if (!isNaN(rowDate) && getMondayKey(rowDate) === thisWeekKey) {
      weekTotalHours += dailyOffice
    }
  })

  Object.keys(swipeTotalsByDateStr).forEach((missingDateStr) => {
    if (processedDates.has(missingDateStr)) return
    const dailyOffice = swipeTotalsByDateStr[missingDateStr]
    if (dailyOffice <= 0 && missingDateStr !== todayStr) return
    const dateParts = missingDateStr.split('-')
    if (dateParts.length < 3) return
    const rowDate = new Date(parseInt(dateParts[2], 10), months[dateParts[1]], parseInt(dateParts[0], 10))
    if (!isNaN(rowDate) && getMondayKey(rowDate) === thisWeekKey) {
      weekTotalHours += dailyOffice
    }
  })

  let exitTime = 'N/A'
  const targetSeconds = 8 * 3600
  if (todayLiveSeconds >= targetSeconds) {
    exitTime = '✅ Target Met'
  } else if (isCurrentlyInToday) {
    const rem = targetSeconds - todayLiveSeconds
    const exitDt = new Date(now.getTime() + rem * 1000)
    let h = exitDt.getHours()
    const m = exitDt.getMinutes()
    const ampm = h >= 12 ? 'PM' : 'AM'
    h = h % 12 || 12
    exitTime = `${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')} ${ampm}`
  }

  const decimal = todayLiveSeconds / 3600
  let hrs = Math.floor(decimal)
  let mins = Math.round((decimal - hrs) * 60)
  if (mins === 60) {
    hrs += 1
    mins = 0
  }

  const dailyPct = Math.min(100, Math.round((todayLiveSeconds / targetSeconds) * 100))
  const weekRem = Math.max(0, 24 - weekTotalHours)
  const weekPct = Math.min(100, Math.round((weekTotalHours / 24) * 100))

  return {
    today: `${hrs.toString().padStart(2, '0')}h ${mins.toString().padStart(2, '0')}m`,
    status: isCurrentlyInToday ? 'IN' : todayLiveSeconds > 0 ? 'OUT' : 'NO SWIPES',
    dailyPct,
    exitTime,
    weekFormatted: formatHhmm(weekTotalHours),
    weekLeft: weekRem > 0 ? `${formatHhmm(weekRem)} left` : '✅ Met',
    weekPct
  }
}

export default function Widget() {
  const [isDark, setIsDark] = useState(() => localStorage.getItem('theme') !== 'light')
  const [attendanceData, setAttendanceData] = useState(() => JSON.parse(localStorage.getItem('cybage_attendance')) || [])
  const [timetableData, setTimetableData] = useState(() => JSON.parse(localStorage.getItem('cybage_timetable')) || [])
  const [syncing, setSyncing] = useState(false)
  const [latestLog, setLatestLog] = useState('')
  const [pinned, setPinned] = useState(true)
  const [compact, setCompact] = useState(false)
  const [, setTick] = useState(0)

  useEffect(() => {
    document.documentElement.style.backgroundColor = 'transparent'
    document.body.style.backgroundColor = 'transparent'
  }, [isDark])

  useEffect(() => {
    let unlisten = null
    let cancelled = false

    const handleData = (data) => {
      if (!data) return
      const isRunning = data.scraper?.status === 'running'
      setSyncing(isRunning)
      const logs = data.scraper?.logs || []
      if (logs.length > 0) {
        setLatestLog(logs[logs.length - 1])
      }
      if (data.scraper?.status === 'success' && data.payload?.attendance_rows?.length > 0) {
        localStorage.setItem('cybage_attendance', JSON.stringify(data.payload.attendance_rows))
        localStorage.setItem('cybage_timetable', JSON.stringify(data.payload.timetable_rows || []))
        setAttendanceData(data.payload.attendance_rows)
        setTimetableData(data.payload.timetable_rows || [])
      }
    }

    invoke('get_scraper_data').then((d) => !cancelled && handleData(d))
    listen('scraper-status-updated', (e) => !cancelled && handleData(e.payload)).then((fn) => {
      if (cancelled) fn()
      else unlisten = fn
    })

    const onStorage = (e) => {
      if (e.key === 'cybage_attendance') {
        setAttendanceData(JSON.parse(e.newValue) || [])
      } else if (e.key === 'cybage_timetable') {
        setTimetableData(JSON.parse(e.newValue) || [])
      } else if (e.key === 'theme') {
        setIsDark(e.newValue !== 'light')
      }
    }
    window.addEventListener('storage', onStorage)

    return () => {
      cancelled = true
      if (unlisten) unlisten()
      window.removeEventListener('storage', onStorage)
    }
  }, [])

  useEffect(() => {
    const timer = setInterval(() => setTick((t) => t + 1), 1000)
    return () => clearInterval(timer)
  }, [])

  const metrics = computeWidgetMetrics(attendanceData, timetableData)

  useEffect(() => {
    invoke('update_tray_title', { title: metrics.today }).catch(() => {})
  }, [metrics.today])

  const handleTogglePin = async () => {
    const next = !pinned
    setPinned(next)
    await invoke('set_widget_pin', { pinned: next })
  }

  const handleToggleCompact = async () => {
    const next = !compact
    setCompact(next)
    await invoke('set_widget_compact', { compact: next })
  }

  const handleSync = async () => {
    const username = localStorage.getItem('cybage_user')
    const password = localStorage.getItem('cybage_pass')
    if (!username || !password) {
      await invoke('focus_main_window')
      return
    }
    setSyncing(true)
    setLatestLog('🚀 Starting sync...')
    await invoke('trigger_refresh', { mode: 'wfo', credentials: { username, password } })
  }

  const outerBg = isDark ? 'bg-[#0b1120] text-slate-100 border-slate-700/60' : 'bg-white text-slate-800 border-slate-200'
  const cardBg = isDark ? 'bg-slate-900/80 border-slate-700/50' : 'bg-slate-50 border-slate-200'
  const subText = isDark ? 'text-slate-400' : 'text-slate-500'

  if (compact) {
    return (
      <div
        className={`relative h-[54px] w-full px-4 py-2 flex items-center justify-between gap-3 select-none border rounded-[18px] overflow-hidden shadow-2xl ${
          isDark
            ? 'bg-gradient-to-r from-[#0b1222] via-[#0f172a] to-[#0b1222] text-slate-100 border-slate-700/70'
            : 'bg-white text-slate-800 border-slate-200'
        }`}
      >
        <div data-tauri-drag-region className="flex items-center gap-3 min-w-0 cursor-move flex-1">
          <span
            className={`w-2.5 h-2.5 rounded-full shrink-0 ${
              metrics.status === 'IN'
                ? 'bg-emerald-400 animate-pulse'
                : metrics.status === 'OUT'
                  ? 'bg-amber-400'
                  : 'bg-slate-500'
            }`}
          />
          <div data-tauri-drag-region className="min-w-0">
            <div data-tauri-drag-region className="flex items-center gap-2">
              <span
                className={`text-[15px] font-black font-mono tracking-tight leading-none ${
                  isDark ? 'text-emerald-400' : 'text-emerald-600'
                }`}
              >
                {metrics.today}
              </span>
              <span
                className={`text-[9px] font-bold uppercase px-1.5 py-0.5 rounded-md border leading-none ${
                  metrics.status === 'IN'
                    ? isDark
                      ? 'bg-emerald-950/60 border-emerald-800 text-emerald-400'
                      : 'bg-emerald-50 border-emerald-200 text-emerald-600'
                    : isDark
                      ? 'bg-slate-800/90 border-slate-700/80 text-slate-200'
                      : 'bg-slate-100 border-slate-300 text-slate-700'
                }`}
              >
                {metrics.status}
              </span>
            </div>
            <p data-tauri-drag-region className={`text-[10px] mt-1 leading-none truncate ${subText}`}>
              Exit: {metrics.exitTime}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-1 shrink-0">
          <button
            onClick={handleSync}
            disabled={syncing}
            title="Sync Portal Data"
            className={`w-7 h-7 rounded-lg flex items-center justify-center text-sm cursor-pointer transition-colors ${
              syncing
                ? 'text-blue-400 animate-spin'
                : isDark
                  ? 'text-blue-400 hover:bg-slate-800/80'
                  : 'text-blue-600 hover:bg-slate-100'
            }`}
          >
            ↻
          </button>
          <button
            onClick={handleToggleCompact}
            title="Expand widget"
            className={`w-7 h-7 rounded-lg flex items-center justify-center text-xs cursor-pointer transition-colors ${
              isDark ? 'text-slate-300 hover:bg-slate-800/80' : 'text-slate-600 hover:bg-slate-100'
            }`}
          >
            ⤢
          </button>
          <button
            onClick={() => invoke('focus_main_window')}
            title="Open main window"
            className={`w-7 h-7 rounded-lg flex items-center justify-center text-xs cursor-pointer transition-colors ${
              isDark ? 'text-slate-300 hover:bg-slate-800/80' : 'text-slate-600 hover:bg-slate-100'
            }`}
          >
            ↗
          </button>
        </div>

        <div className={`absolute bottom-0 left-0 right-0 h-[3px] ${isDark ? 'bg-slate-800/80' : 'bg-slate-200'}`}>
          <div
            className="h-full bg-gradient-to-r from-blue-500 via-indigo-400 to-emerald-400 transition-all duration-500"
            style={{ width: `${metrics.dailyPct}%` }}
          />
        </div>
      </div>
    )
  }

  return (
    <div className={`h-screen w-screen p-3 flex flex-col justify-between select-none border rounded-xl overflow-hidden ${outerBg}`}>
      {/* DRAG HEADER */}
      <div data-tauri-drag-region className="flex items-center justify-between gap-2 cursor-move">
        <div data-tauri-drag-region className="flex items-center gap-2 min-w-0">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              metrics.status === 'IN'
                ? 'bg-emerald-400 animate-pulse'
                : metrics.status === 'OUT'
                  ? 'bg-amber-400'
                  : 'bg-slate-500'
            }`}
          />
          <span data-tauri-drag-region className="text-xs font-bold tracking-tight truncate">
            Cybage Tracker
          </span>
          <span
            className={`text-[9px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded border ${
              isDark ? 'bg-blue-950/60 border-blue-800/70 text-blue-300' : 'bg-blue-50 border-blue-200 text-blue-600'
            }`}
          >
            WFO
          </span>
        </div>

        <div className="flex items-center gap-1 shrink-0">
          <button
            onClick={handleTogglePin}
            title={pinned ? 'Unpin always on top' : 'Pin always on top'}
            className={`w-6 h-6 rounded-md flex items-center justify-center text-[11px] cursor-pointer transition-colors ${
              pinned
                ? isDark
                  ? 'text-blue-400 bg-slate-800/80'
                  : 'text-blue-600 bg-blue-50'
                : isDark
                  ? 'text-slate-500 hover:bg-slate-800'
                  : 'text-slate-400 hover:bg-slate-100'
            }`}
          >
            📌
          </button>
          <button
            onClick={handleToggleCompact}
            title="Compact pill mode"
            className={`w-6 h-6 rounded-md flex items-center justify-center text-[11px] cursor-pointer transition-colors ${
              isDark ? 'text-slate-400 hover:bg-slate-800' : 'text-slate-500 hover:bg-slate-100'
            }`}
          >
            ↙
          </button>
          <button
            onClick={() => invoke('focus_main_window')}
            title="Open main window"
            className={`w-6 h-6 rounded-md flex items-center justify-center text-[11px] cursor-pointer transition-colors ${
              isDark ? 'text-slate-400 hover:bg-slate-800' : 'text-slate-500 hover:bg-slate-100'
            }`}
          >
            ↗
          </button>
          <button
            onClick={() => getCurrentWindow().close()}
            title="Close widget"
            className={`w-6 h-6 rounded-md flex items-center justify-center text-[11px] cursor-pointer transition-colors ${
              isDark ? 'bg-slate-800/80 text-slate-300 hover:bg-red-950/70 hover:text-red-400' : 'bg-slate-100 text-slate-600 hover:bg-red-50 hover:text-red-600'
            }`}
          >
            ✕
          </button>
        </div>
      </div>

      {/* TODAY'S TIME CARD */}
      <div className={`p-3 rounded-xl border space-y-2 ${cardBg}`}>
        <div className="flex items-start justify-between gap-2">
          <div>
            <p className={`text-[10px] font-bold uppercase tracking-wider ${subText}`}>Today&apos;s Time</p>
            <p className={`text-2xl font-black font-mono tracking-tight leading-tight ${isDark ? 'text-emerald-400' : 'text-emerald-600'}`}>
              {metrics.today}
            </p>
          </div>
          <span
            className={`text-[10px] font-bold uppercase px-2.5 py-1 rounded-lg border ${
              metrics.status === 'IN'
                ? isDark
                  ? 'bg-emerald-950/50 border-emerald-800 text-emerald-400'
                  : 'bg-emerald-50 border-emerald-200 text-emerald-600'
                : isDark
                  ? 'bg-slate-800/80 border-slate-700 text-slate-200'
                  : 'bg-white border-slate-300 text-slate-700'
            }`}
          >
            {metrics.status}
          </span>
        </div>

        <div className="space-y-1">
          <div className="flex items-center justify-between text-[10px]">
            <span className={subText}>Daily 8h Goal</span>
            <span className={`font-semibold font-mono ${isDark ? 'text-slate-300' : 'text-slate-700'}`}>{metrics.dailyPct}%</span>
          </div>
          <div className={`w-full h-1.5 rounded-full overflow-hidden ${isDark ? 'bg-slate-800' : 'bg-slate-200'}`}>
            <div
              className="h-full rounded-full bg-gradient-to-r from-blue-500 via-indigo-400 to-emerald-400 transition-all duration-500"
              style={{ width: `${metrics.dailyPct}%` }}
            />
          </div>
        </div>
      </div>

      {/* EST EXIT + THIS WEEK */}
      <div className="grid grid-cols-2 gap-2">
        <div className={`p-2.5 rounded-xl border flex flex-col justify-between ${cardBg}`}>
          <p className={`text-[10px] font-bold uppercase tracking-wider ${subText}`}>Est. Exit</p>
          <p className={`text-sm font-bold font-mono mt-1 ${isDark ? 'text-indigo-400' : 'text-indigo-600'}`}>
            {metrics.exitTime}
          </p>
        </div>

        <div className={`p-2.5 rounded-xl border space-y-1.5 ${cardBg}`}>
          <div className="flex items-center justify-between gap-1 text-[10px]">
            <span className={`font-bold uppercase tracking-wider ${subText}`}>This Week</span>
            <span className={`font-semibold truncate ${metrics.weekLeft.includes('✅') ? 'text-emerald-400' : subText}`}>
              {metrics.weekLeft}
            </span>
          </div>
          <p className="text-xs font-bold font-mono">
            {metrics.weekFormatted} <span className={subText}>/ 24h</span>
          </p>
          <div className={`w-full h-1 rounded-full overflow-hidden ${isDark ? 'bg-slate-800' : 'bg-slate-200'}`}>
            <div
              className="h-full rounded-full bg-blue-500 transition-all duration-500"
              style={{ width: `${metrics.weekPct}%` }}
            />
          </div>
        </div>
      </div>

      {/* FOOTER BAR */}
      <div className="flex items-center justify-between gap-2 pt-0.5">
        {syncing && latestLog ? (
          <span className={`text-[10px] font-mono truncate flex-1 ${isDark ? 'text-emerald-400' : 'text-emerald-600'}`}>
            {latestLog}
          </span>
        ) : (
          <span className={`text-[10px] flex items-center gap-1.5 ${subText}`}>
            <span>🖥️</span>
            <span>Desktop Layer</span>
          </span>
        )}
        <button
          onClick={handleSync}
          disabled={syncing}
          className={`px-3 py-1 rounded-lg text-[11px] font-semibold transition-all cursor-pointer flex items-center gap-1.5 shrink-0 ${
            syncing
              ? isDark
                ? 'bg-slate-800 text-slate-400 border border-slate-700'
                : 'bg-slate-200 text-slate-500'
              : 'bg-blue-600 hover:bg-blue-500 text-white shadow-sm'
          }`}
        >
          <span className={syncing ? 'animate-spin inline-block' : ''}>↻</span>
          <span>{syncing ? 'Syncing' : 'Sync'}</span>
        </button>
      </div>
    </div>
  )
}
