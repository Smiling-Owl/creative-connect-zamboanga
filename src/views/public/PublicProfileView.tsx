import { Link, useParams } from 'react-router';
import { PublicProfileCard } from '../../components/PublicProfileCard';
import { publicProfileById } from '../../domain/publicProfile';
import { useDemo } from '../../state/store';

export function PublicProfileView() {
  const { profileId = '' } = useParams();
  const { state } = useDemo();
  const profile = publicProfileById(state.data, profileId);
  if (!profile)
    return (
      <section className="public-card">
        <h2>This profile is not publicly listed</h2>
        <p>It may be private or no longer available.</p>
        <Link to="/directory">Return to the directory</Link>
      </section>
    );
  return (
    <PublicProfileCard profile={profile} eyebrow="Public profile · fictional">
      <section className="notice notice-info">
        <h3>Ask the council about this creative</h3>
        <p>{'Council contact route (placeholder — not yet approved). No inquiry is sent from this prototype.'}</p>
      </section>
    </PublicProfileCard>
  );
}
