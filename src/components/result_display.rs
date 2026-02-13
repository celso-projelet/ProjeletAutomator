use crate::models::AutomateResponse;
use leptos::*;

#[component]
pub fn ResultsDisplay(result: ReadSignal<Option<AutomateResponse>>) -> impl IntoView {
    view! {
        {move || {
            result.get().map(|response| {
                let status = response.status.clone();
                let ai_summary = response.ai_summary.clone();
                let corrections = response.corrections.clone();
                let helpers = response.helpers.clone();
                let error = response.error.clone();
                let results = response.results.clone();
                let error_view = error
                    .map(|message| view! { <p><strong>"Erro: "</strong>{message}</p> }.into_view())
                    .unwrap_or_else(|| view! { <></> }.into_view());
                let corrections_view = if corrections.is_empty() {
                    view! { <p>"Sem correcoes sugeridas."</p> }.into_view()
                } else {
                    view! {
                        <ul>
                            {corrections
                                .into_iter()
                                .map(|correction| view! { <li>{correction}</li> })
                                .collect_view()}
                        </ul>
                    }
                    .into_view()
                };
                let helpers_view = if helpers.is_empty() {
                    view! { <p>"Sem helpers adicionais."</p> }.into_view()
                } else {
                    view! {
                        <ul>
                            {helpers
                                .into_iter()
                                .map(|helper| view! { <li>{helper}</li> })
                                .collect_view()}
                        </ul>
                    }
                    .into_view()
                };

                view! {
                    <section class="results">
                        <h2>"Resultado da Automacao"</h2>
                        <p><strong>"Status: "</strong>{status}</p>
                        <p><strong>"Resumo AI: "</strong>{ai_summary}</p>
                        {error_view}

                        <h3>"Correcoes"</h3>
                        {corrections_view}

                        <h3>"Helpers"</h3>
                        {helpers_view}

                        <h3>"Detalhes por Site"</h3>
                        <ul>
                            {results
                                .into_iter()
                                .map(|site| {
                                    let label = if site.error.is_some() { "Com erro" } else { "OK" };
                                    let details = format!("{:#?}", site);
                                    view! {
                                        <li>
                                            <strong>{format!("{} ({})", site.url, label)}</strong>
                                            <pre>{details}</pre>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                    </section>
                }
            })
        }}
    }
}
