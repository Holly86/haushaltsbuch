import { Fragment } from 'react';

/** Zeigt einen Dateipfad so, dass er bei Platzmangel hinter einem „\“ oder „/“ umbricht. Der Text bleibt unverändert. */
export function Pfad({ pfad }: { pfad: string }) {
  const teile = pfad.split(/(?<=[\\/])/);
  return (
    <>
      {teile.map((teil, nummer) => (
        <Fragment key={nummer}>
          {teil}
          <wbr />
        </Fragment>
      ))}
    </>
  );
}
