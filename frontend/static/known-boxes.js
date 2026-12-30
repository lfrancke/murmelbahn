try {
  if (/"(sets|corrections)":\{"/.test(localStorage.getItem('murmelbahn.inventory'))) {
    document.documentElement.classList.add('has-boxes');
  }
} catch {
  // Without storage there are no boxes to know about.
}
