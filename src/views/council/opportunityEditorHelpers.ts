export function opportunityFieldTarget(message: string): string {
  const match = message.match(/Add a title|Name the provider|Describe what participants|Describe the cost|responsible council owner|Capacity must|calendar deadline|date or schedule|location or delivery mode|who is eligible|next step|council contact route/i)?.[0] ?? '';
  return /title/i.test(match) ? 'opp-title'
    : /provider/i.test(match) ? 'opp-provider'
      : /participants/i.test(match) ? 'opp-description'
        : /cost/i.test(match) ? 'opp-cost'
          : /owner/i.test(match) ? 'opp-owner'
            : /capacity/i.test(match) ? 'opp-capacity'
              : /deadline/i.test(match) ? 'opp-deadline'
                : /date/i.test(match) ? 'opp-date'
                  : /location/i.test(match) ? 'opp-location'
                    : /eligible/i.test(match) ? 'opp-eligibility'
                      : /next step/i.test(match) ? 'opp-next-step'
                        : 'opp-contact';
}
