import { HashRouter, Route, Routes } from 'react-router';
import { Layout, NotFound, ViewPage } from './app/AppShell';
import { VIEWS } from './routes';
import { DemoStoreProvider } from './state/store';

export function App() {
  return (
    <DemoStoreProvider>
      <HashRouter>
        <Routes>
          <Route element={<Layout />}>
            {VIEWS.map((view) => (
              <Route key={`${view.id}-${view.path}`} path={view.path} element={<ViewPage view={view} />} />
            ))}
            <Route path="*" element={<NotFound />} />
          </Route>
        </Routes>
      </HashRouter>
    </DemoStoreProvider>
  );
}
