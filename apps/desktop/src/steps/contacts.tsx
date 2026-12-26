import { useEffect } from 'react';
import { ContactCopies } from '../contacts/copies';
import { Door } from '../contacts/door';
import { Edit } from '../contacts/edit';
import { Reading } from '../contacts/reading';
import { Review } from '../contacts/review';
import { Run } from '../contacts/run';
import { openContacts } from '../state/contacts';
import { useApp } from '../state/store';

/** The contacts of an account, which are not in the iPhone that is on the cable. */
export function ContactsStep() {
  const { view, open, editing, job } = useApp(({ contacts }) => contacts);
  useEffect(() => { void openContacts(); }, []);
  if (view === 'reading') return <Reading />;
  if (view === 'run' && job) return <Run job={job} />;
  if (!open || view === 'door') return <Door />;
  if (view === 'copies') return <ContactCopies />;
  const contact = view === 'edit' ? open.contacts.find(({ id }) => id === editing?.id) : undefined;
  return contact && editing ? <Edit key={contact.id} contact={contact} fields={editing.fields} /> : <Review open={open} />;
}
