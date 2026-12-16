import { Link } from 'react-router';
import { GUIDANCE, GUIDANCE_DISCLAIMER } from '../../fixtures/guidance';

export function Guidance() {
  return (
    <div className="public-stack">
      <section className="notice notice-warning">
        <h2>Example guidance only</h2>
        <p>{GUIDANCE_DISCLAIMER}</p>
      </section>
      <div className="public-grid">
        {GUIDANCE.map((card) => (
          <article className="public-card" key={card.id}>
            <p className="eyebrow">
              {card.topic === 'ip' ? 'Work and rights' : card.topic === 'formalization' ? 'Registration' : 'Support'}
            </p>
            <h2>{card.title}</h2>
            <p>{card.summary}</p>
            <p className="muted">
              {card.sourceLabel}
              <br />
              Last reviewed {card.lastReviewed}
            </p>
          </article>
        ))}
      </div>
      <p>
        <Link to="/access?mode=help">Ask for registration help</Link>
      </p>
    </div>
  );
}
