{{- define "e6paint.name" -}}
{{- printf "%s-%s" .Release.Name .Chart.Name | replace "." "-" | trunc 53 | trimSuffix "-" -}}
{{- end -}}

{{- define "e6paint.labels" -}}
app.kubernetes.io/name: {{ .Chart.Name }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}
