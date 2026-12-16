import { Link } from 'react-router';
import { HELP_ROUTE } from './publicCopy';

export function Welcome() {
  return (
    <div className="public-stack">
      <section className="welcome-panel">
        <img className="hero-logo" src="./junto-logo-512.png" alt="" width={260} height={173} decoding="async" />
        <p className="eyebrow">A proposed service concept · fictional demo</p>
        <h2>Make your creative practice easier for the council to find.</h2>
        <p>
          JUNTO helps adult creatives record their practice and hear about council support. You can register on your own
          or sit with a coordinator at a fictional barangay or school site.
        </p>
        <div className="action-row">
          <Link className="btn btn-primary" to="/access?mode=signup">
            Start registration
          </Link>
          <Link className="btn btn-secondary" to="/access?mode=help">
            Get help registering
          </Link>
        </div>
      </section>
      <section className="public-grid" aria-label="Explore the service">
        <article className="public-card">
          <h3>Find creatives</h3>
          <p>Browse members who chose to be publicly listed.</p>
          <Link to="/directory">Open the directory</Link>
        </article>
        <article className="public-card">
          <h3>Find support</h3>
          <p>See fictional clinics, workshops, and other opportunities.</p>
          <Link to="/opportunities">Browse opportunities</Link>
        </article>
        <article className="public-card">
          <h3>Understand your options</h3>
          <p>Read example information about registration, work records, and support.</p>
          <Link to="/guidance">Read support guidance</Link>
        </article>
      </section>
      <section className="public-card">
        <h2>What registration does and does not do</h2>
        <ul>
          <li>It gives the council a record of your creative practice and a way to consider you for support.</li>
          <li>It is not a business permit or certification.</li>
          <li>Verification confirms council membership checks; it is not a rating of your work.</li>
          <li>Registration does not guarantee work, a referral, or a place in an activity.</li>
          <li>You can receive support without appearing in the public directory.</li>
        </ul>
      </section>
      <section className="public-card">
        <h2>Need someone beside you?</h2>
        <p>
          Fictional demo sites show how in-person help may work. Ask the council to confirm a real coordinator route
          before visiting.
        </p>
        <p>{HELP_ROUTE}</p>
      </section>
    </div>
  );
}
