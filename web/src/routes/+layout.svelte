<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import { onMount, type Snippet } from 'svelte';
	import LanguageChoice from '#lib/LanguageChoice.svelte';
	import OwnPassword from '#lib/OwnPassword.svelte';
	import { session } from '#lib/session.svelte.ts';
	import SetUp from '#lib/SetUp.svelte';
	import SignIn from '#lib/SignIn.svelte';
	import { language, t } from '#lib/text.svelte.ts';

	let { children }: { children: Snippet } = $props();

	onMount(() => session.read());
	$effect(() => {
		document.documentElement.lang = language();
	});

	const links = $derived([
		{ href: '/studies', text: t('menu-studies') },
		{ href: '/watchlist', text: t('menu-watchlist') },
		{ href: '/portfolio', text: t('menu-portfolio') },
		{ href: '/proposals', text: t('menu-proposals') }
	]);
	/** The administrator's pages, under one disclosure so that the bar holds on one line in French
	 * at 1280 px (UX review 2026-12-18, item 12). */
	const administration = $derived(
		session.installation?.member?.access_level === 'administrator'
			? [
					{ href: '/accounts', text: t('menu-accounts') },
					{ href: '/agent-keys', text: t('menu-agent-keys') },
					{ href: '/mail', text: t('menu-mail') },
					{ href: '/backups', text: t('menu-backups') },
					{ href: '/log', text: t('menu-log') },
					{ href: '/provider', text: t('menu-provider') }
				]
			: []
	);
	const own = $derived({ href: '/account', text: t('menu-own-account') });
	const inAdministration = $derived(administration.some((l) => l.href === page.url.pathname));

	let menuOpen = $state(false);
	let menuButton = $state<HTMLButtonElement | null>(null);
	let menu = $state<HTMLElement | null>(null);

	// A page reached through the menu closes it.
	$effect(() => {
		void page.url.pathname;
		menuOpen = false;
	});

	/** Escape closes the menu and gives the focus back to its button. */
	function menuKey(e: KeyboardEvent) {
		if (e.key === 'Escape' && menuOpen) {
			e.preventDefault();
			menuOpen = false;
			menuButton?.focus();
		}
	}

	/** A click or the focus outside the menu closes it. */
	function outside(e: Event) {
		const target = e.target as Node | null;
		if (!menuOpen || !target) return;
		if (menu?.contains(target) || menuButton?.contains(target)) return;
		menuOpen = false;
	}

	const linkClass =
		'underline-offset-4 hover:underline aria-[current=page]:font-semibold aria-[current=page]:text-primary';
</script>

<svelte:window onclick={outside} onfocusin={outside} onkeydown={menuKey} />

{#if session.refusal}
	<main class="mx-auto max-w-sm space-y-4 px-4 py-20 text-center">
		<p role="alert">{session.refusal.text()}</p>
		<button
			type="button"
			onclick={() => session.read()}
			class="button-filled px-4 py-2 font-medium"
		>
			{t('try-again')}
		</button>
	</main>
{:else if !session.installation}
	<p role="status" class="py-20 text-center text-muted">{t('loading')}</p>
{:else if session.installation.needs_setup}
	<SetUp />
{:else if !session.installation.member}
	<SignIn />
{:else if session.installation.member.must_change_password}
	<OwnPassword />
{:else}
	<div class="flex min-h-screen flex-col">
		<header class="border-b border-line bg-white">
			<div class="mx-auto flex max-w-5xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
				<a href="/" class="text-lg font-semibold text-primary">{t('app-name')}</a>
				<nav aria-label={t('menu')} class="mr-auto flex flex-wrap items-center gap-x-4 gap-y-1 text-sm">
					{#each links as link (link.href)}
						<a
							href={link.href}
							aria-current={page.url.pathname === link.href ? 'page' : undefined}
							class={linkClass}
						>
							{link.text}
						</a>
					{/each}
					{#if administration.length > 0}
						<!-- A disclosure, not an ARIA menu: Tab moves through its links, Escape closes it. -->
						<div class="relative">
							<button
								type="button"
								bind:this={menuButton}
								aria-expanded={menuOpen}
								aria-controls="administration-menu"
								onclick={() => (menuOpen = !menuOpen)}
								class="flex min-h-6 items-center gap-1 underline-offset-4 hover:underline max-sm:min-h-8 {inAdministration
									? 'font-semibold text-primary'
									: ''}"
							>
								{t('menu-administration')}<span aria-hidden="true" class="text-muted"
									>{menuOpen ? '▴' : '▾'}</span
								>
							</button>
							<ul
								id="administration-menu"
								bind:this={menu}
								hidden={!menuOpen}
								class="absolute left-0 z-30 mt-2 min-w-48 rounded-lg border border-line bg-white py-1 shadow-md"
							>
								{#each administration as link (link.href)}
									<li>
										<a
											href={link.href}
											aria-current={page.url.pathname === link.href ? 'page' : undefined}
											class="block px-3 py-2 hover:bg-surface {linkClass}"
										>
											{link.text}
										</a>
									</li>
								{/each}
							</ul>
						</div>
					{/if}
					<a
						href={own.href}
						aria-current={page.url.pathname === own.href ? 'page' : undefined}
						class={linkClass}
					>
						{own.text}
					</a>
				</nav>
				{#if session.notice}
					<p role="alert" class="text-sm text-error">{session.notice.text()}</p>
				{/if}
				<LanguageChoice />
				<span class="max-w-60 truncate text-sm">{session.installation.member.name}</span>
				<button
					type="button"
					onclick={() => session.signOut()}
					class="button px-3 py-1 text-sm"
				>
					{t('sign-out')}
				</button>
			</div>
		</header>
		<main tabindex="-1" {@attach session.welcome} class="mx-auto w-full max-w-5xl flex-1 px-4 py-8 outline-none">{@render children()}</main>
		<footer
			class="mx-auto flex w-full max-w-5xl flex-wrap justify-between gap-2 px-4 py-6 text-sm text-muted"
		>
			<span>{t('app-notice')}</span>
			<span>{t('app-version', { version: session.installation.version })}</span>
		</footer>
	</div>
{/if}
