import { useEffect, useRef, useState } from 'react';
import { Link, NavLink, Outlet, useLocation } from 'react-router';
import { DemoControls } from '../demo/DemoControls';
import { AccessDenied, Button, PageHeader } from '../components/ui';
import { ROLE_LABEL } from '../labels';
import { NAV, canOpen, type ViewDef } from '../routes';
import { useDemo } from '../state/store';
import { PublicView } from '../views/public/PublicViews';
import { IntakeView } from '../views/intake/IntakeViews';
import { CoordinatorView } from '../views/coordinator/CoordinatorViews';
import { CouncilView, CreativeProfileView } from '../views/council/CouncilViews';
import { CouncilOpportunityView } from '../views/council/OpportunityViews';
import { CreativeReferralView } from '../views/intake/CreativeReferralViews';
import { INTAKE_FOCUS_TARGETS } from './focus';
import { isNavItemActive } from './navigation';

export function Layout() {
  const { actor, persona, notice, dismissNotice } = useDemo();
  const location = useLocation();

  // Phone menu state (UI only). Any route or persona change closes it, including Back/Forward to a page where it was open.
  const menuKey = `${location.pathname}${location.search}|${persona.id}`;
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuKeySeen, setMenuKeySeen] = useState(menuKey);
  if (menuKeySeen !== menuKey) {
    setMenuKeySeen(menuKey);
    setMenuOpen(false);
  }
  const menuButton = useRef<HTMLButtonElement>(null);
  const header = useRef<HTMLElement>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const onKey = (event: KeyboardEvent) => {
      // Only Escape pressed within the header closes the menu, so focus elsewhere on the page is never moved.
      if (event.key !== 'Escape' || !(event.target instanceof Node) || !header.current?.contains(event.target)) return;
      setMenuOpen(false);
      menuButton.current?.focus();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [menuOpen]);

  useEffect(() => {
    const requestedFocus = new URLSearchParams(location.search).get('focus');
    const targetId = location.pathname === '/apply' ? INTAKE_FOCUS_TARGETS[requestedFocus ?? ''] : undefined;
    const target = targetId ? document.getElementById(targetId) : null;
    if (target instanceof HTMLElement) {
      target.focus();
      target.scrollIntoView({ block: 'nearest' });
      return;
    }
    document.querySelector<HTMLHeadingElement>('main h1')?.focus();
  }, [location.pathname, location.search]);

  const area = actor.role === 'guest' ? 'public' : actor.role;
  return (
    <div className="app-shell" data-area={area}>
      <a className="skip-link" href="#main">
        Skip to main content
      </a>
      <DemoControls />
      <header className="site-header" ref={header}>
        <div className="wordmark">
          <a href="#/">
            <img
              className="brand-logo"
              src="./junto-logo-512.png"
              alt="JUNTO"
              width={54}
              height={36}
              decoding="async"
            />
            {/* Visible wordmark. Hidden from assistive tech so the link's name is the img alt, not "JUNTO JUNTO". */}
            <span className="brand-name" aria-hidden="true">
              JUNTO
            </span>
          </a>
          <span>Proposed service concept for the Zamboanga City Creative Council — not an official council site</span>
          <span className="prototype-marker">Prototype · fictional · this browser only</span>
        </div>
        <button
          type="button"
          className="menu-toggle"
          ref={menuButton}
          aria-expanded={menuOpen}
          aria-controls="primary-nav"
          onClick={() => setMenuOpen(!menuOpen)}
        >
          Menu
        </button>
        <nav aria-label="Main" id="primary-nav" className={menuOpen ? 'is-open' : undefined}>
          <ul className="nav-list">
            {NAV[actor.role].map((item) => {
              const active = isNavItemActive(actor.role, item.to, location.pathname, location.search);
              return (
                <li key={item.to}>
                  {active === undefined ? (
                    <NavLink to={item.to} className={({ isActive }) => (isActive ? 'nav-link is-active' : 'nav-link')}>
                      {item.label}
                    </NavLink>
                  ) : (
                    <Link
                      to={item.to}
                      className={active ? 'nav-link is-active' : 'nav-link'}
                      aria-current={active ? 'page' : undefined}
                    >
                      {item.label}
                    </Link>
                  )}
                </li>
              );
            })}
          </ul>
        </nav>
        <p className="persona">
          Viewing as <strong>{persona.label}</strong>, {ROLE_LABEL[actor.role].toLowerCase()}
        </p>
      </header>
      <div role="status" aria-live="polite" className="status-region">
        {notice ? (
          <div className="notice notice-warning">
            <span>{notice}</span>{' '}
            <Button variant="quiet" onClick={dismissNotice}>
              Dismiss
            </Button>
          </div>
        ) : null}
      </div>
      <main id="main" tabIndex={-1}>
        <Outlet />
      </main>
      <footer className="site-footer">
        Use fictional details only. Changes stay in this browser. No account credentials are checked and no messages are
        sent.
      </footer>
    </div>
  );
}

export function ViewPage({ view }: { view: ViewDef }) {
  const { actor } = useDemo();
  useEffect(() => {
    document.title = `${view.title} — JUNTO (prototype)`;
  }, [view.title]);

  if (!canOpen(view, actor.role)) {
    return (
      <>
        <PageHeader id={view.id} title={view.title} />
        <AccessDenied title={view.title} />
      </>
    );
  }

  return (
    <>
      <PageHeader id={view.id} title={view.title} />
      <ViewContent view={view} />
    </>
  );
}

function ViewContent({ view }: { view: ViewDef }) {
  const { actor, state } = useDemo();
  switch (view.id) {
    case 'P01':
    case 'P02':
    case 'P03':
    case 'P04':
    case 'P05':
    case 'P06':
    case 'A01':
    case 'A02':
      return <PublicView id={view.id} />;
    case 'R01':
    case 'R02':
    case 'C01':
      return <IntakeView id={view.id} />;
    case 'F01':
    case 'F02':
      return <CoordinatorView id={view.id} />;
    case 'M01':
    case 'M02':
      return <CouncilView id={view.id} />;
    case 'C02': {
      const recordId = state.data.records.find((record) => record.personId === actor.id)?.id ?? 'none';
      return <CreativeProfileView key={`${actor.id}:${recordId}`} />;
    }
    case 'C03':
      return <CreativeReferralView />;
    case 'M03':
    case 'M04':
    case 'M05':
      return <CouncilOpportunityView id={view.id} />;
  }
}

export function NotFound() {
  return (
    <>
      <PageHeader id="—" title="Page not found" />
      <p>
        This address does not match a screen in the prototype. <a href="#/">Go to the welcome page</a>.
      </p>
    </>
  );
}
