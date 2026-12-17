import Dashboard from './Dashboard'
import Widget from './Widget'

export default function App() {
  const isWidget = new URLSearchParams(window.location.search).get('widget') === '1'
  return isWidget ? <Widget /> : <Dashboard />
}
