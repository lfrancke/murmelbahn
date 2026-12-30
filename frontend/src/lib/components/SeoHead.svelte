<!--
  Centralised <svelte:head> for SEO/GEO. Renders title, description, canonical,
  Open Graph and Twitter Card meta tags. Per-page values come from the page's
  `seo` data; absolute URLs come from the layout's `origin` + `path` data.
-->
<script lang="ts">
  import { page } from '$app/state';
  import { SITE_NAME, buildPageTitle } from '$lib/seo';
  import { SITE_PICTURE } from '$lib/pictures';
  import { t } from '$lib/i18n/messages';
  import { localPath } from '$lib/i18n/links';
  const m = $derived(t(page.data.lang));

  const pageSeo = $derived(
    page.data.seo as
      | {
          title?: string;
          description?: string;
          image?: string;
          imageSize?: [number, number];
          noindex?: boolean;
        }
      | undefined
  );
  const origin = $derived((page.data.origin as string | undefined) ?? '');
  const path = $derived((page.data.path as string | undefined) ?? '/');

  const failed = $derived(page.error !== null);
  const title = $derived(
    buildPageTitle(
      failed
        ? page.status === 404
          ? m.error.notFound
          : m.error.failed
        : (pageSeo?.title ?? m.site.defaultTitle)
    )
  );
  const image = $derived(`${origin}${pageSeo?.image ?? SITE_PICTURE}`);
  const description = $derived(pageSeo?.description ?? m.site.defaultDescription);
  const canonical = $derived(`${origin}${path}`);
  const english = $derived(`${origin}${localPath(path, 'en')}`);
  const german = $derived(`${origin}${localPath(path, 'de')}`);
</script>

<svelte:head>
  <title>{title}</title>
  <meta name="description" content={description} />
  <link rel="canonical" href={canonical} />
  {#if !failed}
    <link rel="alternate" hreflang="en" href={english} />
    <link rel="alternate" hreflang="de" href={german} />
    <link rel="alternate" hreflang="x-default" href={english} />
  {/if}

  <meta property="og:type" content="website" />
  <meta property="og:site_name" content={SITE_NAME} />
  <meta property="og:title" content={title} />
  <meta property="og:description" content={description} />
  <meta property="og:url" content={canonical} />
  <meta property="og:locale" content={m.site.locale} />
  <meta property="og:locale:alternate" content={page.data.lang === 'de' ? 'en' : 'de'} />

  <meta property="og:image" content={image} />
  <meta property="og:image:width" content={String(pageSeo?.imageSize?.[0] ?? 1200)} />
  <meta property="og:image:height" content={String(pageSeo?.imageSize?.[1] ?? 630)} />

  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:image" content={image} />
  <meta name="twitter:title" content={title} />
  <meta name="twitter:description" content={description} />

  <!-- Generous robots directives, the hub is intentionally public. -->
  <meta
    name="robots"
    content={failed || pageSeo?.noindex
      ? 'noindex'
      : 'index, follow, max-image-preview:large, max-snippet:-1'}
  />
</svelte:head>
