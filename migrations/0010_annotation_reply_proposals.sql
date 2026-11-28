ALTER TABLE annotation_replies
    ADD COLUMN proposal_id INTEGER REFERENCES content_proposals(id) ON DELETE SET NULL;

CREATE INDEX annotation_replies_proposal_id
    ON annotation_replies(proposal_id) WHERE proposal_id IS NOT NULL;
