import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/ui';
import {
  GUIDANCE,
  GUIDANCE_DISCLAIMER,
  GUIDANCE_TOPIC_LABELS,
  type GuidanceTopic,
} from '../../fixtures/guidance';

const TOPICS: GuidanceTopic[] = ['formalization', 'ip', 'support'];

export function Guidance() {
  const [topic, setTopic] = useState<'all' | GuidanceTopic>('all');
  const visible = topic === 'all' ? GUIDANCE : GUIDANCE.filter((card) => card.topic === topic);
  return (
    <div className="public-stack">
      <section className="public-card">
        <p className="eyebrow">Prepared demo guidance · pending council confirmation</p>
        <h2>Where to start</h2>
        <p>
          Plain-language starting points for registering your practice, handling business-permit questions, keeping
          records of your work, and finding support. These cards are prepared demo content so the council can review
          and replace them before real use.
        </p>
        <div className="action-row">
          <Link className="btn btn-primary" to="/access?mode=signup">
            Start registration
          </Link>
          <Link className="btn btn-secondary" to="/access?mode=help">
            Get help registering
          </Link>
          <Link className="btn btn-secondary" to="/opportunities">
            Browse opportunities
          </Link>
        </div>
      </section>
      <section className="notice notice-warning" aria-labelledby="guidance-disclaimer-title">
        <p className="notice-title" id="guidance-disclaimer-title">
          Prepared for council review — not legal advice
        </p>
        <div>
          <p>{GUIDANCE_DISCLAIMER}</p>
        </div>
      </section>
      <section aria-labelledby="guidance-topics-title">
        <h2 id="guidance-topics-title">Browse by topic</h2>
        <div className="action-row" role="group" aria-label="Filter guidance by topic">
          <Button variant="secondary" aria-pressed={topic === 'all'} onClick={() => setTopic('all')}>
            All topics ({GUIDANCE.length})
          </Button>
          {TOPICS.map((item) => (
            <Button
              key={item}
              variant="secondary"
              aria-pressed={topic === item}
              onClick={() => setTopic(item)}
            >
              {GUIDANCE_TOPIC_LABELS[item]} ({GUIDANCE.filter((card) => card.topic === item).length})
            </Button>
          ))}
        </div>
        <p className="muted" role="status" aria-live="polite">
          Showing {visible.length} of {GUIDANCE.length} guidance cards
          {topic === 'all' ? '.' : ` in ${GUIDANCE_TOPIC_LABELS[topic]}.`}
        </p>
      </section>
      <div className="public-grid">
        {visible.map((card) => (
          <article className="public-card" key={card.id}>
            <p className="eyebrow">{GUIDANCE_TOPIC_LABELS[card.topic]}</p>
            <h3>{card.title}</h3>
            <p>{card.summary}</p>
            <ul>
              {card.points.map((point) => (
                <li key={point}>{point}</li>
              ))}
            </ul>
            {card.nextStep ? <Link to={card.nextStep.to}>{card.nextStep.label}</Link> : null}
            <p className="muted">
              {card.sourceLabel}
              <br />
              Last reviewed {card.lastReviewed}
            </p>
          </article>
        ))}
      </div>
      <section className="public-card" aria-labelledby="guidance-help-title">
        <h2 id="guidance-help-title">Still not sure where to start?</h2>
        <p>
          You can ask for registration help without creating an account first. In the current prototype, all people,
          sites, and opportunities are fictional and no message is sent.
        </p>
        <div className="action-row">
          <Link className="btn btn-secondary" to="/access?mode=help">
            Get help registering
          </Link>
          <Link className="btn btn-secondary" to="/directory">
            See the public directory
          </Link>
        </div>
      </section>
    </div>
  );
}
